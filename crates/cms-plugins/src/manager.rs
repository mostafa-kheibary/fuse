//! Plugin discovery, lifecycle, health tracking, event dispatch and job scheduling.
use crate::manifest::Manifest;
use crate::migrate;
use crate::runtime::{event_matches, Host, Limits, PluginRuntime, Registry};
use anyhow::{anyhow, bail, Result};
use chrono::{DateTime, Utc};
use cms_core::{db, AppState};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};

#[derive(Debug, Clone, Serialize, Default)]
pub struct Health {
    /// "inactive" | "ok" | "degraded" | "failing" | "failed"
    pub status: String,
    pub error_count: u64,
    pub consecutive_errors: u32,
    pub last_error: Option<String>,
    pub last_error_at: Option<DateTime<Utc>>,
    pub last_ok_at: Option<DateTime<Utc>>,
}

impl Health {
    fn new(status: &str) -> Self {
        Health { status: status.into(), ..Default::default() }
    }
    pub fn ok(&mut self) {
        self.consecutive_errors = 0;
        self.last_ok_at = Some(Utc::now());
        if self.status != "inactive" && self.status != "failed" {
            self.status = "ok".into();
        }
    }
    pub fn err(&mut self, msg: &str) {
        self.error_count += 1;
        self.consecutive_errors += 1;
        self.last_error = Some(msg.chars().take(500).collect());
        self.last_error_at = Some(Utc::now());
        if self.status != "failed" && self.status != "inactive" {
            self.status = if self.consecutive_errors >= 5 { "failing" } else { "degraded" }.into();
        }
    }
}

pub struct Entry {
    pub manifest: Manifest,
    pub dir: PathBuf,
    pub installed: bool,
    pub active: bool,
    pub granted: BTreeSet<String>,
    pub runtime: Option<Arc<PluginRuntime>>,
    pub health: Arc<Mutex<Health>>,
}

pub(crate) struct Inner {
    pub state: AppState,
    pub plugins: RwLock<BTreeMap<String, Entry>>,
    pub limits: Limits,
    pub lifecycle: tokio::sync::Mutex<()>,
    /// Serializes uploads, which span several lifecycle steps.
    pub installing: tokio::sync::Mutex<()>,
}

#[derive(Clone)]
pub struct PluginManager {
    pub(crate) inner: Arc<Inner>,
}

impl PluginManager {
    /// Discover plugins in `DATA_DIR/plugins`, read persisted state and re-activate previously active plugins.
    pub async fn new(state: AppState) -> PluginManager {
        let mgr = PluginManager { inner: Arc::new(Inner { state, plugins: RwLock::new(BTreeMap::new()), limits: Limits::default(), lifecycle: tokio::sync::Mutex::new(()), installing: tokio::sync::Mutex::new(()) }) };
        if let Err(e) = mgr.discover().await {
            tracing::error!(error = %e, "plugin discovery failed");
        }
        let mut to_activate: Vec<String> = {
            let p = mgr.inner.plugins.read().unwrap();
            p.iter().filter(|(_, e)| e.installed && e.active).map(|(k, _)| k.clone()).collect()
        };
        // dependencies first
        let deps: HashMap<String, Vec<String>> = {
            let p = mgr.inner.plugins.read().unwrap();
            p.iter().map(|(k, e)| (k.clone(), e.manifest.dependencies.clone())).collect()
        };
        to_activate = order_by_deps(to_activate, &deps);
        for id in to_activate {
            if let Err(e) = mgr.activate_inner(&id, None, true).await {
                tracing::error!(plugin = %id, error = %e, "failed to activate plugin at startup");
            }
        }
        mgr
    }

    /// Scan the plugins directory (non-destructive for already-loaded plugins) and sync persisted state.
    pub async fn discover(&self) -> Result<()> {
        let dir = self.inner.state.config.plugins_dir();
        let mut found: Vec<(Manifest, PathBuf)> = Vec::new();
        if dir.is_dir() {
            for ent in std::fs::read_dir(&dir)? {
                let path = ent?.path();
                if !path.is_dir() || !path.join("plugin.json").is_file() {
                    continue;
                }
                match Manifest::load(&path) {
                    Ok(m) => {
                        if path.file_name().map(|n| n.to_string_lossy() != m.id.as_str()).unwrap_or(false) {
                            tracing::warn!(plugin = %m.id, dir = %path.display(), "plugin directory name differs from manifest id");
                        }
                        if found.iter().any(|(x, _)| x.id == m.id) {
                            tracing::error!(plugin = %m.id, "duplicate plugin id, ignoring {}", path.display());
                        } else {
                            found.push((m, path));
                        }
                    }
                    Err(e) => tracing::error!(dir = %path.display(), error = %e, "invalid plugin manifest"),
                }
            }
        } else {
            tracing::info!(dir = %dir.display(), "plugins directory not found");
        }
        // Persisted state
        let rows: Vec<(String, String, i64)> = sqlx::query_as("SELECT id, version, active FROM plugins")
            .fetch_all(&self.inner.state.pool)
            .await
            .unwrap_or_default();
        let perms: Vec<(String, String, i64)> = sqlx::query_as("SELECT plugin_id, capability, granted FROM plugin_permissions")
            .fetch_all(&self.inner.state.pool)
            .await
            .unwrap_or_default();
        let mut map = self.inner.plugins.write().unwrap();
        for (m, d) in found {
            let row = rows.iter().find(|r| r.0 == m.id);
            let granted: BTreeSet<String> = perms.iter().filter(|p| p.0 == m.id && p.2 != 0).map(|p| p.1.clone()).collect();
            match map.get_mut(&m.id) {
                Some(e) => {
                    e.manifest = m;
                    e.dir = d;
                }
                None => {
                    let active = row.map(|r| r.2 != 0).unwrap_or(false);
                    map.insert(
                        m.id.clone(),
                        Entry {
                            manifest: m,
                            dir: d,
                            installed: row.is_some(),
                            active,
                            granted,
                            runtime: None,
                            health: Arc::new(Mutex::new(Health::new("inactive"))),
                        },
                    );
                }
            }
        }
        Ok(())
    }

    // ------------------------------------------------------------ lifecycle

    pub async fn activate(&self, id: &str, grant: Option<Vec<String>>) -> Result<()> {
        self.activate_inner(id, grant, false).await
    }

    async fn activate_inner(&self, id: &str, grant: Option<Vec<String>>, startup: bool) -> Result<()> {
        let _g = self.inner.lifecycle.lock().await;
        let (manifest, dir, was_installed, prev_granted, health) = {
            let p = self.inner.plugins.read().unwrap();
            let e = p.get(id).ok_or_else(|| anyhow!("unknown plugin '{id}'"))?;
            if e.runtime.is_some() && e.active {
                return Ok(());
            }
            (e.manifest.clone(), e.dir.clone(), e.installed, e.granted.clone(), e.health.clone())
        };
        // dependencies must be active
        for dep in &manifest.dependencies {
            let ok = self.inner.plugins.read().unwrap().get(dep).map(|e| e.active && e.runtime.is_some()).unwrap_or(false);
            if !ok {
                bail!("dependency '{dep}' is not active");
            }
        }
        // capability approval: explicit grant list, else (at startup) previous grants, else everything requested.
        let requested = manifest.capability_set();
        let granted: BTreeSet<String> = match grant {
            Some(g) => g.into_iter().filter(|c| requested.contains(c)).collect(),
            None if startup && !prev_granted.is_empty() => prev_granted.intersection(&requested).cloned().collect(),
            None => requested.clone(),
        };
        let result = self.do_activate(&manifest, &dir, was_installed, &granted).await;
        match result {
            Ok(rt) => {
                {
                    let mut p = self.inner.plugins.write().unwrap();
                    if let Some(e) = p.get_mut(id) {
                        e.runtime = Some(rt);
                        e.active = true;
                        e.installed = true;
                        e.granted = granted;
                    }
                }
                *health.lock().unwrap() = Health::new("ok");
                self.persist(id, &manifest, true, "active", None, Some(&requested)).await;
                self.inner.state.events.emit("plugin.activated", json!({ "id": id, "version": manifest.version }));
                tracing::info!(plugin = id, "plugin activated");
                Ok(())
            }
            Err(e) => {
                let msg = e.to_string();
                tracing::error!(plugin = id, error = %msg, "plugin activation failed");
                {
                    let mut p = self.inner.plugins.write().unwrap();
                    if let Some(en) = p.get_mut(id) {
                        en.runtime = None;
                        en.active = false;
                    }
                }
                {
                    let mut h = health.lock().unwrap();
                    *h = Health::new("failed");
                    h.err(&msg);
                    h.status = "failed".into();
                }
                self.persist(id, &manifest, false, "error", Some(&msg), None).await;
                Err(e)
            }
        }
    }

    async fn do_activate(&self, m: &Manifest, dir: &PathBuf, was_installed: bool, granted: &BTreeSet<String>) -> Result<Arc<PluginRuntime>> {
        let id = m.id.clone();
        let pool = self.inner.state.pool.clone();
        // Previously installed version (for upgrade hook)
        let prev: Option<(String,)> = sqlx::query_as("SELECT version FROM plugins WHERE id = $1").bind(&id).fetch_optional(&pool).await?;
        migrate::apply(&pool, &id, dir).await?;

        let mut eff = m.clone();
        eff.permissions = granted.iter().cloned().collect();
        let events = self.inner.state.events.clone();
        let host = Host { pool: pool.clone(), handle: tokio::runtime::Handle::current(), emit: Arc::new(move |n, p| events.emit(n, p)) };
        let rt = PluginRuntime::new(eff, dir.clone(), Some(host), self.inner.limits.clone())?;
        {
            let rt = rt.clone();
            blocking(move || rt.load_main()).await?;
        }
        let reg = rt.registry();
        self.apply_registry(&id, &reg).await?;

        let is_new = !was_installed || prev.is_none();
        let prev_version = prev.map(|p| p.0);
        {
            let rt = rt.clone();
            let new_version = m.version.clone();
            blocking(move || {
                if is_new {
                    rt.call_lifecycle("install", vec![])?;
                } else if let Some(pv) = prev_version.filter(|pv| *pv != new_version) {
                    rt.call_lifecycle("upgrade", vec![Value::String(pv)])?;
                }
                rt.call_lifecycle("activate", vec![])?;
                Ok(())
            })
            .await?;
        }
        Ok(rt)
    }

    /// Persist registrations (entities' tables, permissions, role grants, content types) to the core.
    async fn apply_registry(&self, id: &str, reg: &Registry) -> Result<()> {
        let pool = &self.inner.state.pool;
        for e in &reg.entities {
            sqlx::query(&e.create_table_sql(db::kind())).execute(pool).await.map_err(|er| anyhow!("creating table for entity '{}': {er}", e.name))?;
        }
        for (name, desc) in &reg.permissions {
            cms_core::permissions::register(pool, name, desc).await.map_err(|e| anyhow!("registering permission {name}: {e}"))?;
        }
        for (role, perms) in &reg.grants {
            let refs: Vec<&str> = perms.iter().map(|s| s.as_str()).collect();
            if let Err(e) = cms_core::roles::grant(pool, role, &refs).await {
                tracing::warn!(plugin = id, role = %role, error = %e, "role grant failed");
            }
        }
        for ct in &reg.content_types {
            let name = ct.get("name").and_then(|n| n.as_str()).unwrap_or_default();
            if !crate::entity::valid_ident(name) {
                tracing::warn!(plugin = id, name, "invalid content type name, skipped");
                continue;
            }
            let label = ct.get("label").and_then(|n| n.as_str()).unwrap_or(name);
            let fields = ct.get("fields").cloned().unwrap_or_else(|| json!([]));
            let fields = if fields.is_object() {
                Value::Array(fields.as_object().unwrap().iter().map(|(k, v)| { let mut o = v.clone(); if let Some(m) = o.as_object_mut() { m.insert("name".into(), json!(k)); } o }).collect())
            } else { fields };
            sqlx::query(
                "INSERT INTO content_types (name, label, fields, plugin_id, created_at, updated_at) VALUES ($1,$2,$3,$4,$5,$5) \
                 ON CONFLICT (name) DO UPDATE SET label = EXCLUDED.label, fields = EXCLUDED.fields, updated_at = EXCLUDED.updated_at \
                 WHERE content_types.plugin_id = EXCLUDED.plugin_id",
            )
            .bind(name)
            .bind(label)
            .bind(db::json(&fields))
            .bind(id)
            .bind(db::now())
            .execute(pool)
            .await?;
        }
        Ok(())
    }

    async fn persist(&self, id: &str, m: &Manifest, active: bool, status: &str, error: Option<&str>, grant: Option<&BTreeSet<String>>) {
        let pool = &self.inner.state.pool;
        let manifest = serde_json::to_value(m).unwrap_or(Value::Null);
        let r = sqlx::query(
            "INSERT INTO plugins (id, name, version, active, status, error, manifest, installed_at, updated_at) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$8) \
             ON CONFLICT (id) DO UPDATE SET name=EXCLUDED.name, version=EXCLUDED.version, active=EXCLUDED.active, \
             status=EXCLUDED.status, error=EXCLUDED.error, manifest=EXCLUDED.manifest, updated_at=EXCLUDED.updated_at",
        )
        .bind(id)
        .bind(&m.name)
        .bind(&m.version)
        .bind(db::flag(active))
        .bind(status)
        .bind(error)
        .bind(db::json(&manifest))
        .bind(db::now())
        .execute(pool)
        .await;
        if let Err(e) = r {
            tracing::error!(plugin = id, error = %e, "failed to persist plugin state");
        }
        if let Some(requested) = grant {
            let granted: BTreeSet<String> = self.inner.plugins.read().unwrap().get(id).map(|e| e.granted.clone()).unwrap_or_default();
            for cap in requested {
                let _ = sqlx::query(
                    "INSERT INTO plugin_permissions (plugin_id, capability, granted, granted_at) VALUES ($1,$2,$3,$4) \
                     ON CONFLICT (plugin_id, capability) DO UPDATE SET granted = EXCLUDED.granted, granted_at = EXCLUDED.granted_at",
                )
                .bind(id)
                .bind(cap)
                .bind(db::flag(granted.contains(cap)))
                .bind(db::now())
                .execute(pool)
                .await;
            }
        }
    }

    pub async fn deactivate(&self, id: &str) -> Result<()> {
        let _g = self.inner.lifecycle.lock().await;
        let (rt, manifest, health) = {
            let p = self.inner.plugins.read().unwrap();
            let e = p.get(id).ok_or_else(|| anyhow!("unknown plugin '{id}'"))?;
            for (oid, o) in p.iter() {
                if o.active && o.manifest.dependencies.iter().any(|d| d == id) {
                    bail!("plugin '{oid}' depends on '{id}'");
                }
            }
            (e.runtime.clone(), e.manifest.clone(), e.health.clone())
        };
        if let Some(rt) = rt {
            let r = blocking(move || rt.call_lifecycle("deactivate", vec![])).await;
            if let Err(e) = r {
                tracing::warn!(plugin = id, error = %e, "deactivate hook failed (deactivating anyway)");
            }
        }
        {
            let mut p = self.inner.plugins.write().unwrap();
            if let Some(e) = p.get_mut(id) {
                e.runtime = None;
                e.active = false;
            }
        }
        *health.lock().unwrap() = Health::new("inactive");
        self.persist(id, &manifest, false, "inactive", None, None).await;
        self.inner.state.events.emit("plugin.deactivated", json!({ "id": id }));
        Ok(())
    }

    /// Uninstall: runs `plugin.uninstall()`, removes plugin state and its files. Data tables are kept unless `purge`.
    pub async fn uninstall(&self, id: &str, purge: bool) -> Result<()> {
        let _installing = self.inner.installing.lock().await;
        if self.inner.plugins.read().unwrap().get(id).map(|e| e.active).unwrap_or(false) {
            self.deactivate(id).await?;
        }
        let _g = self.inner.lifecycle.lock().await;
        let (manifest, dir, installed) = {
            let p = self.inner.plugins.read().unwrap();
            let e = p.get(id).ok_or_else(|| anyhow!("unknown plugin '{id}'"))?;
            (e.manifest.clone(), e.dir.clone(), e.installed)
        };
        if installed {
            self.uninstall_state(id, &manifest, &dir, purge).await?;
        }
        // The server owns the files: remove them and forget the plugin.
        let files = self.inner.state.config.plugins_dir().join(id);
        if files.exists() {
            tokio::fs::remove_dir_all(&files).await?;
        }
        self.inner.plugins.write().unwrap().remove(id);
        self.inner.state.events.emit("plugin.uninstalled", json!({ "id": id, "purged": purge }));
        Ok(())
    }

    /// Run the uninstall hook and remove the plugin's database state (and its data when `purge`).
    async fn uninstall_state(&self, id: &str, manifest: &Manifest, dir: &std::path::Path, purge: bool) -> Result<()> {
        // Run the uninstall hook in a throwaway runtime.
        let events = self.inner.state.events.clone();
        let host = Host { pool: self.inner.state.pool.clone(), handle: tokio::runtime::Handle::current(), emit: Arc::new(move |n, p| events.emit(n, p)) };
        let rt = PluginRuntime::new(manifest.clone(), dir.to_path_buf(), Some(host), self.inner.limits.clone())?;
        let r = blocking(move || {
            rt.load_main()?;
            rt.call_lifecycle("uninstall", vec![Value::Bool(purge)])
        })
        .await;
        if let Err(e) = r {
            tracing::warn!(plugin = id, error = %e, "uninstall hook failed");
        }
        let pool = &self.inner.state.pool;
        if purge {
            let others: Vec<String> = self.inner.plugins.read().unwrap().keys().filter(|k| k.starts_with(&format!("{id}_"))).cloned().collect();
            // Listing tables is the one catalog query each database spells differently.
            let (tables, cascade) = match db::kind() {
                db::Kind::Sqlite => ("SELECT name FROM sqlite_master WHERE type = 'table'", ""),
                db::Kind::Postgres => ("SELECT CAST(tablename AS TEXT) FROM pg_tables WHERE schemaname = current_schema()", " CASCADE"),
            };
            let rows: Vec<(String,)> = sqlx::query_as(tables).fetch_all(pool).await?;
            for (t,) in rows {
                if !t.starts_with(&format!("plugin_{id}_")) || others.iter().any(|o| t.starts_with(&format!("plugin_{o}_"))) {
                    continue;
                }
                sqlx::query(&format!("DROP TABLE IF EXISTS \"{}\"{cascade}", t.replace('"', ""))).execute(pool).await?;
            }
            sqlx::query("DELETE FROM plugin_migrations WHERE plugin_id = $1").bind(id).execute(pool).await?;
            sqlx::query("DELETE FROM settings WHERE key LIKE $1 ESCAPE '\\'").bind(format!("{}.%", id.replace('_', "\\_"))).execute(pool).await?;
            sqlx::query("DELETE FROM content_types WHERE plugin_id = $1").bind(id).execute(pool).await?;
        }
        sqlx::query("DELETE FROM plugin_permissions WHERE plugin_id = $1").bind(id).execute(pool).await?;
        sqlx::query("DELETE FROM plugins WHERE id = $1").bind(id).execute(pool).await?;
        Ok(())
    }

    // ------------------------------------------------------------ install from an archive

    /// Install or upgrade a plugin from an uploaded .zip / .tar.gz into `DATA_DIR/plugins/<id>`.
    /// Returns the new manifest and whether an installed copy was replaced. An active plugin is
    /// deactivated for the swap and re-activated after it (running its `upgrade` hook), keeping its
    /// data, settings and grants; if that fails the previous files are put back and re-activated.
    pub async fn install_archive(&self, bytes: axum::body::Bytes, file_name: String) -> cms_core::Result<(Manifest, bool)> {
        use cms_core::Error;
        let _g = self.inner.installing.lock().await;
        let config = self.inner.state.config.clone();
        let tmp = config.tmp_dir();
        let (unpacked, manifest) = tokio::task::spawn_blocking(move || -> cms_core::Result<_> {
            let u = cms_core::archive::unpack(&bytes, &file_name, &tmp, Default::default())?;
            let m = check_plugin_dir(&u.root).map_err(|e| Error::BadRequest(e.to_string()))?;
            Ok((u, m))
        })
        .await
        .map_err(|e| Error::Internal(e.to_string()))??;
        let id = manifest.id.clone();
        let dest = config.plugins_dir().join(&id);
        let previous = {
            let p = self.inner.plugins.read().unwrap();
            p.get(&id).filter(|e| e.active).map(|e| (e.granted.clone(), e.manifest.clone()))
        };
        if previous.is_some() {
            self.deactivate(&id).await.map_err(|e| Error::Conflict(format!("cannot upgrade '{id}': {e}")))?;
        }
        let upgraded = match unpacked.install(&dest) {
            Ok(u) => u,
            Err(e) => {
                if let Some((granted, _)) = &previous {
                    let _ = self.activate(&id, Some(granted.iter().cloned().collect())).await;
                }
                return Err(e);
            }
        };
        self.discover().await?;
        let Some((granted, old)) = previous else { return Ok((manifest, upgraded)) };
        // Keep earlier grants; capabilities the new version adds are approved by uploading it.
        let old_requested = old.capability_set();
        let grant: Vec<String> = manifest.permissions.iter().filter(|c| granted.contains(*c) || !old_requested.contains(*c)).cloned().collect();
        if let Err(e) = self.activate(&id, Some(grant)).await {
            if upgraded {
                unpacked.restore(&dest)?;
                // the failed activation recorded the new version; the upgrade hook must not see it
                let _ = sqlx::query("UPDATE plugins SET version = $1 WHERE id = $2").bind(&old.version).bind(&id).execute(&self.inner.state.pool).await;
                self.discover().await?;
                if let Err(e2) = self.activate(&id, Some(granted.into_iter().collect())).await {
                    tracing::error!(plugin = %id, error = %e2, "re-activating the previous version failed");
                }
            }
            return Err(Error::BadRequest(format!("plugin '{id}' {} failed to activate, the previous version was restored: {e}", manifest.version)));
        }
        Ok((manifest, upgraded))
    }

    // ------------------------------------------------------------ introspection

    pub fn list(&self) -> Vec<Value> {
        let p = self.inner.plugins.read().unwrap();
        p.values().map(info_json).collect()
    }

    pub fn get(&self, id: &str) -> Option<Value> {
        let p = self.inner.plugins.read().unwrap();
        let e = p.get(id)?;
        let mut v = info_json(e);
        if let Some(rt) = &e.runtime {
            let r = rt.registry();
            v["registry"] = serde_json::to_value(&r).unwrap_or(Value::Null);
        }
        Some(v)
    }

    pub fn health(&self, id: &str) -> Option<Health> {
        self.inner.plugins.read().unwrap().get(id).map(|e| e.health.lock().unwrap().clone())
    }

    /// Navigation/pages/widgets/components registered by active plugins (ordered by plugin id).
    pub fn admin_registry(&self) -> Value {
        let p = self.inner.plugins.read().unwrap();
        let mut out = json!({ "navigation": [], "pages": [], "widgets": [], "components": [], "settings": [], "content_types": [] });
        for e in p.values().filter(|e| e.active) {
            let Some(rt) = &e.runtime else { continue };
            let r = rt.registry();
            let push = |key: &str, items: &[Value], out: &mut Value| {
                out[key].as_array_mut().unwrap().extend(items.iter().cloned());
            };
            push("navigation", &r.nav, &mut out);
            push("pages", &r.pages, &mut out);
            push("widgets", &r.widgets, &mut out);
            push("components", &r.components, &mut out);
            let settings: Vec<Value> = r.settings.iter().map(|s| { let mut s = s.clone(); s["plugin"] = json!(e.manifest.id); s }).collect();
            push("settings", &settings, &mut out);
            let cts: Vec<Value> = r.content_types.clone();
            push("content_types", &cts, &mut out);
        }
        out["nav"] = out["navigation"].clone();
        out
    }

    pub(crate) fn active_runtimes(&self) -> Vec<(String, Arc<PluginRuntime>, Arc<Mutex<Health>>)> {
        let p = self.inner.plugins.read().unwrap();
        p.iter().filter(|(_, e)| e.active).filter_map(|(k, e)| e.runtime.clone().map(|r| (k.clone(), r, e.health.clone()))).collect()
    }

    pub(crate) fn runtime_for(&self, id: &str) -> Option<(Arc<PluginRuntime>, Arc<Mutex<Health>>)> {
        let p = self.inner.plugins.read().unwrap();
        let e = p.get(id)?;
        if !e.active {
            return None;
        }
        Some((e.runtime.clone()?, e.health.clone()))
    }

    // ------------------------------------------------------------ background tasks

    /// Start the event dispatcher and cron scheduler. Call once from within the Tokio runtime.
    pub fn start(&self) {
        let m = self.clone();
        tokio::spawn(async move {
            let mut rx = m.inner.state.events.subscribe();
            loop {
                match rx.recv().await {
                    Ok(ev) => {
                        for (id, rt, health) in m.active_runtimes() {
                            let interested = { rt.registry().events.iter().any(|(p, _)| event_matches(p, &ev.name)) };
                            if !interested {
                                continue;
                            }
                            let (name, payload) = (ev.name.clone(), ev.payload.clone());
                            tokio::spawn(async move {
                                let res = tokio::task::spawn_blocking(move || rt.dispatch_event(&name, &payload)).await;
                                match res {
                                    Ok(errs) if errs.is_empty() => health.lock().unwrap().ok(),
                                    Ok(errs) => {
                                        for e in &errs {
                                            tracing::warn!(plugin = %id, "{e}");
                                            health.lock().unwrap().err(e);
                                        }
                                    }
                                    Err(e) => health.lock().unwrap().err(&format!("event handler panicked: {e}")),
                                }
                            });
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => tracing::warn!(skipped = n, "plugin event dispatcher lagged"),
                    Err(_) => break,
                }
            }
        });
        let m = self.clone();
        tokio::spawn(async move { m.scheduler().await });
    }

    async fn scheduler(self) {
        let mut next: HashMap<(String, String), DateTime<Utc>> = HashMap::new();
        let running: Arc<Mutex<HashSet<(String, String)>>> = Arc::new(Mutex::new(HashSet::new()));
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(5));
        loop {
            tick.tick().await;
            let now = Utc::now();
            let mut live = HashSet::new();
            for (pid, rt, health) in self.active_runtimes() {
                for job in rt.registry().jobs {
                    let key = (pid.clone(), job.id.clone());
                    live.insert(key.clone());
                    let due = *next.entry(key.clone()).or_insert_with(|| crate::jobs::next_after(&job.schedule, now).unwrap_or(now + chrono::Duration::days(365)));
                    if due > now {
                        continue;
                    }
                    next.insert(key.clone(), crate::jobs::next_after(&job.schedule, now).unwrap_or(now + chrono::Duration::days(365)));
                    if !running.lock().unwrap().insert(key.clone()) {
                        tracing::warn!(plugin = %pid, job = %job.id, "previous run still active, skipping");
                        continue;
                    }
                    let (rt, health, running, pool) = (rt.clone(), health.clone(), running.clone(), self.inner.state.pool.clone());
                    let (pid2, jid, hid, sched) = (pid.clone(), job.id.clone(), job.handler_id.clone(), job.schedule.clone());
                    tokio::spawn(async move {
                        let started = Utc::now();
                        let timeout = rt.job_timeout();
                        let res = tokio::task::spawn_blocking(move || rt.call_handler(&hid, Value::Null, timeout)).await;
                        let err: Option<String> = match res {
                            Ok(Ok(_)) => None,
                            Ok(Err(e)) => Some(e.to_string()),
                            Err(e) => Some(format!("job panicked: {e}")),
                        };
                        match &err {
                            None => health.lock().unwrap().ok(),
                            Some(e) => {
                                tracing::warn!(plugin = %pid2, job = %jid, error = %e, "plugin job failed");
                                health.lock().unwrap().err(&format!("job {jid}: {e}"));
                            }
                        }
                        let _ = sqlx::query(
                            "INSERT INTO jobs (id, kind, plugin_id, status, schedule, last_error, run_at, created_at, started_at, finished_at, attempts) \
                             VALUES ($1,$2,$3,$4,$5,$6,$7,$7,$7,$8,1)",
                        )
                        .bind(db::new_id())
                        .bind(format!("plugin:{pid2}:{jid}"))
                        .bind(&pid2)
                        .bind(if err.is_some() { "failed" } else { "done" })
                        .bind(sched)
                        .bind(err)
                        .bind(db::ts(started))
                        .bind(db::now())
                        .execute(&pool)
                        .await;
                        running.lock().unwrap().remove(&(pid2, jid));
                    });
                }
            }
            next.retain(|k, _| live.contains(k));
        }
    }
}

/// What activation needs from a plugin directory, checked before it is installed.
fn check_plugin_dir(dir: &std::path::Path) -> Result<Manifest> {
    if !dir.join("plugin.json").is_file() {
        bail!("no plugin.json found: put it at the root of the archive or in a single top-level folder");
    }
    let m = Manifest::load(dir).map_err(|e| anyhow!("invalid plugin.json: {e}"))?;
    if !dir.join(&m.main).is_file() {
        bail!("main file '{}' named in plugin.json is missing", m.main);
    }
    migrate::validate_dir(&m.id, dir)?;
    Ok(m)
}

fn info_json(e: &Entry) -> Value {
    let h = e.health.lock().unwrap().clone();
    let status = if e.active { "active" } else if e.installed { "inactive" } else { "available" };
    let (routes, jobs) = e.runtime.as_ref().map(|r| { let g = r.registry(); (g.routes.len(), g.jobs.len()) }).unwrap_or((0, 0));
    json!({
        "id": e.manifest.id,
        "name": e.manifest.name,
        "version": e.manifest.version,
        "description": e.manifest.description,
        "status": status,
        "installed": e.installed,
        "active": e.active,
        "dependencies": e.manifest.dependencies,
        "permissions": e.manifest.permissions,
        "granted_permissions": e.granted,
        "frontend": e.manifest.frontend,
        "routes": routes,
        "jobs": jobs,
        "health": h,
    })
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    match tokio::task::spawn_blocking(f).await {
        Ok(r) => r,
        Err(e) => Err(anyhow!("plugin task panicked: {e}")),
    }
}

pub fn order_by_deps(ids: Vec<String>, deps: &HashMap<String, Vec<String>>) -> Vec<String> {
    let set: HashSet<_> = ids.iter().cloned().collect();
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    fn visit(id: &str, deps: &HashMap<String, Vec<String>>, set: &HashSet<String>, seen: &mut HashSet<String>, out: &mut Vec<String>) {
        if !seen.insert(id.to_string()) {
            return;
        }
        for d in deps.get(id).into_iter().flatten() {
            if set.contains(d) {
                visit(d, deps, set, seen, out);
            }
        }
        out.push(id.to_string());
    }
    for id in &ids {
        visit(id, deps, &set, &mut seen, &mut out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dep_order() {
        let mut d = HashMap::new();
        d.insert("b".to_string(), vec!["a".to_string()]);
        d.insert("c".to_string(), vec!["b".to_string()]);
        let o = order_by_deps(vec!["c".into(), "b".into(), "a".into()], &d);
        assert_eq!(o, vec!["a", "b", "c"]);
    }
    #[test]
    fn health_transitions() {
        let mut h = Health::new("ok");
        h.err("x");
        assert_eq!(h.status, "degraded");
        for _ in 0..5 {
            h.err("x");
        }
        assert_eq!(h.status, "failing");
        h.ok();
        assert_eq!(h.status, "ok");
    }
}

