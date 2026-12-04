//! Fuse theme engine: registry, routing, SSR, theme editor storage/API, page cache.
pub mod api;
pub mod data;
pub mod manifest;
pub mod ssr;
pub mod store;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::response::{IntoResponse, Response};
use axum::Router;
use cms_core::auth::CurrentUser;
use cms_core::AppState;
use serde_json::{json, Map, Value};
use tokio::sync::{OnceCell, RwLock};

pub use data::{DataProvider, DataScope};
pub use manifest::ThemeManifest;
pub use ssr::{NodeSsrEngine, SsrEngine};

use crate::manifest::{substitute, RouteSpec};
use crate::ssr::{DataQuery, SsrRequest};

const MAX_RENDER_PASSES: usize = 5;
pub const ASSET_PREFIX: &str = "/themes-assets";
pub const ACTIVE_THEME_KEY: &str = "active_theme";

#[derive(Clone)]
pub struct ThemeInfo {
    pub manifest: ThemeManifest,
    pub dir: PathBuf,
}

impl ThemeInfo {
    pub fn dist(&self) -> PathBuf {
        self.dir.join("dist")
    }
    pub fn built(&self) -> bool {
        self.dist().join("build.json").exists()
    }
    pub fn build_info(&self) -> Option<Value> {
        serde_json::from_slice(&std::fs::read(self.dist().join("build.json")).ok()?).ok()
    }
    pub fn fields(&self) -> Vec<Value> {
        std::fs::read(self.dist().join("fields.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .and_then(|v| v["fields"].as_array().cloned())
            .unwrap_or_default()
    }
}

#[derive(Clone)]
pub struct CachedPage {
    pub status: u16,
    pub html: Arc<String>,
}

pub struct Rendered {
    pub status: u16,
    pub redirect: Option<String>,
    pub html: String,
    pub cacheable: bool,
}

pub struct Inner {
    pub app: AppState,
    pub engine: Arc<dyn SsrEngine>,
    pub providers: data::Providers,
    cache: RwLock<HashMap<String, CachedPage>>,
    active: RwLock<Option<String>>,
    ready: OnceCell<()>,
    /// Serializes theme uploads and deletes.
    installing: tokio::sync::Mutex<()>,
}

/// Result of [`ThemeManager::install_archive`].
pub struct Installed {
    pub id: String,
    pub upgraded: bool,
    pub built: bool,
    pub build_log: String,
}

/// Cheap-to-clone handle; also the axum state of the theme router.
#[derive(Clone)]
pub struct ThemeManager(pub Arc<Inner>);

impl std::ops::Deref for ThemeManager {
    type Target = Inner;
    fn deref(&self) -> &Inner {
        &self.0
    }
}

impl ThemeManager {
    /// Uses the Node SSR worker. Spawns the cache-invalidation listener when called inside a tokio runtime.
    pub fn new(app: AppState) -> Self {
        data::set_loopback_port(&app.config.bind_addr);
        let script = NodeSsrEngine::locate_script();
        Self::with_engine(app, Arc::new(NodeSsrEngine::new(script)))
    }

    /// Plug in another engine (e.g. an embedded deno_core one).
    pub fn with_engine(app: AppState, engine: Arc<dyn SsrEngine>) -> Self {
        let m = ThemeManager(Arc::new(Inner {
            app,
            engine,
            providers: Default::default(),
            cache: Default::default(),
            active: Default::default(),
            ready: OnceCell::new(),
            installing: Default::default(),
        }));
        if tokio::runtime::Handle::try_current().is_ok() {
            let m2 = m.clone();
            tokio::spawn(async move { m2.listen_events().await });
        }
        m
    }

    pub fn router(&self) -> Router {
        api::router(self.clone())
    }

    /// Lazily create our tables (theme_revisions) once.
    pub async fn ready(&self) -> anyhow::Result<()> {
        self.ready.get_or_try_init(|| async { store::ensure_schema(&self.app.pool).await }).await?;
        Ok(())
    }

    // ---------- registry ----------
    pub fn scan(&self) -> Vec<ThemeInfo> {
        let dir = self.app.config.themes_dir();
        let mut out = vec![];
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                let p = e.path();
                let Ok(text) = std::fs::read_to_string(p.join("theme.json")) else { continue };
                match ThemeManifest::parse(&text) {
                    Ok(manifest) => out.push(ThemeInfo { manifest, dir: p }),
                    Err(err) => tracing::warn!(dir = %p.display(), error = %err, "invalid theme.json"),
                }
            }
        }
        out.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
        out
    }

    pub fn theme(&self, id: &str) -> Option<ThemeInfo> {
        self.scan().into_iter().find(|t| t.manifest.id == id)
    }

    pub async fn active_id(&self) -> Option<String> {
        if let Some(a) = self.active.read().await.clone() {
            return Some(a);
        }
        let stored = cms_core::settings::get(&self.app.pool, ACTIVE_THEME_KEY).await.ok().flatten();
        let id = stored.and_then(|v| v.as_str().map(String::from)).filter(|id| self.theme(id).is_some()).or_else(|| {
            // default: the first built theme
            self.scan().into_iter().find(|t| t.built()).map(|t| t.manifest.id)
        });
        *self.active.write().await = id.clone();
        id
    }

    pub async fn active_theme(&self) -> Option<ThemeInfo> {
        let id = self.active_id().await?;
        self.theme(&id)
    }

    pub async fn activate(&self, id: &str) -> anyhow::Result<()> {
        let t = self.theme(id).ok_or_else(|| anyhow::anyhow!("theme {id} not found"))?;
        if !t.built() {
            anyhow::bail!("theme {id} has not been built (run `cms theme build {id}`)");
        }
        cms_core::settings::set(&self.app.pool, ACTIVE_THEME_KEY, &json!(id)).await?;
        *self.active.write().await = Some(id.to_string());
        self.invalidate_all().await;
        self.app.events.emit("theme.activated", json!({"theme": id}));
        Ok(())
    }

    /// Run the Node build for a theme (build.mjs next to the SSR worker) and refresh caches.
    pub async fn build(&self, id: &str) -> anyhow::Result<String> {
        let t = self.theme(id).ok_or_else(|| anyhow::anyhow!("theme {id} not found"))?;
        let text = build_dir(&t.dir).await?;
        let _ = self.engine.invalidate().await;
        self.invalidate_all().await;
        Ok(text)
    }

    /// Install or upgrade a theme from an uploaded .zip / .tar.gz into `DATA_DIR/themes/<id>`.
    /// A theme without `dist/build.json` is built before it is moved into place. A failed build still
    /// installs the theme (unbuilt), except when it would replace the active theme, which is kept.
    /// Stored theme settings are keyed by id and stay as they are.
    pub async fn install_archive(&self, bytes: axum::body::Bytes, file_name: String) -> cms_core::Result<Installed> {
        use cms_core::Error;
        let _g = self.installing.lock().await;
        let tmp = self.app.config.tmp_dir();
        let (unpacked, manifest) = tokio::task::spawn_blocking(move || -> cms_core::Result<_> {
            let u = cms_core::archive::unpack(&bytes, &file_name, &tmp, Default::default())?;
            let text = std::fs::read_to_string(u.root.join("theme.json"))
                .map_err(|_| Error::BadRequest("no theme.json found: put it at the root of the archive or in a single top-level folder".into()))?;
            let m = ThemeManifest::parse(&text).map_err(|e| Error::BadRequest(format!("invalid theme.json: {e}")))?;
            if m.id.len() > 64 {
                return Err(Error::BadRequest("theme id is longer than 64 characters".into()));
            }
            Ok((u, m))
        })
        .await
        .map_err(|e| Error::Internal(e.to_string()))??;
        let id = manifest.id.clone();
        let (built, build_log) = if unpacked.root.join("dist/build.json").is_file() {
            (true, "prebuilt (dist/build.json found), build skipped".to_string())
        } else {
            match build_dir(&unpacked.root).await {
                Ok(log) => (true, log),
                Err(e) => (false, e.to_string()),
            }
        };
        if !built && self.active_id().await.as_deref() == Some(id.as_str()) {
            return Err(Error::BadRequest(format!("theme '{id}' is active and the new version failed to build, so the installed version was kept.\n{build_log}")));
        }
        let upgraded = unpacked.install(&self.app.config.themes_dir().join(&id))?;
        drop(unpacked);
        let _ = self.engine.invalidate().await;
        self.invalidate_all().await;
        Ok(Installed { id, upgraded, built, build_log })
    }

    /// Delete an inactive theme's files, stored settings, revisions and static pages.
    /// Returns the number of settings rows removed.
    pub async fn delete(&self, id: &str) -> cms_core::Result<u64> {
        use cms_core::Error;
        let _g = self.installing.lock().await;
        let t = self.theme(id).ok_or_else(|| Error::NotFound(format!("theme '{id}'")))?;
        if self.active_id().await.as_deref() == Some(id) {
            return Err(Error::Conflict(format!("theme '{id}' is active: activate another theme first")));
        }
        self.ready().await?;
        tokio::fs::remove_dir_all(&t.dir).await?;
        let pool = &self.app.pool;
        let n = sqlx::query("DELETE FROM theme_settings WHERE theme = $1").bind(id).execute(pool).await?.rows_affected();
        sqlx::query("DELETE FROM theme_revisions WHERE theme = $1").bind(id).execute(pool).await?;
        let _ = tokio::fs::remove_dir_all(self.app.config.data_dir.join("static").join(id)).await;
        Ok(n)
    }

    // ---------- cache ----------
    pub async fn invalidate_all(&self) {
        self.cache.write().await.clear();
    }

    pub async fn cache_len(&self) -> usize {
        self.cache.read().await.len()
    }

    /// Clear cached pages whenever content/settings/theme data changes.
    async fn listen_events(self) {
        let mut rx = self.app.events.subscribe();
        loop {
            match rx.recv().await {
                Ok(ev) => {
                    let n = ev.name.as_str();
                    const PREFIXES: &[&str] = &["content", "blog", "category", "categories", "tag", "settings", "theme", "plugin", "entity", "media"];
                    if PREFIXES.iter().any(|p| n == *p || n.starts_with(&format!("{p}.")) || n.starts_with(&format!("{p}:"))) {
                        if n == "theme.activated" || n.starts_with("settings") {
                            *self.active.write().await = None;
                        }
                        self.invalidate_all().await;
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => self.invalidate_all().await,
                Err(_) => break,
            }
        }
    }

    // ---------- rendering ----------
    /// Render the page at `path` (with `query`) using the active theme.
    pub async fn render_path(
        &self,
        theme: &ThemeInfo,
        path: &str,
        query: &HashMap<String, String>,
        user: Option<&CurrentUser>,
        preview: bool,
    ) -> anyhow::Result<Rendered> {
        self.ready().await?;
        let (route, params, page, matched) = match theme.manifest.match_route(path) {
            Some((r, p)) => (Some(r.clone()), p, r.page.clone(), true),
            None => (None, HashMap::new(), theme.manifest.not_found.clone(), false),
        };
        let mut r = self.render_page(theme, route.as_ref(), &page, path, &params, query, user, preview).await?;
        if !matched {
            r.status = 404;
        }
        Ok(r)
    }

    #[allow(clippy::too_many_arguments)]
    async fn render_page(
        &self,
        theme: &ThemeInfo,
        route: Option<&RouteSpec>,
        page: &str,
        path: &str,
        params: &HashMap<String, String>,
        query: &HashMap<String, String>,
        user: Option<&CurrentUser>,
        preview: bool,
    ) -> anyhow::Result<Rendered> {
        let pool = &self.app.pool;
        let id = &theme.manifest.id;
        let fields = store::effective(pool, id, preview).await?;
        let site = data::site_settings(pool).await;
        let scope = DataScope { include_drafts: preview };

        // request-scoped data cache, pre-seeded from the route's preload list
        let mut cache: Map<String, Value> = Map::new();
        if let Some(r) = route {
            for p in &r.preload {
                let opts = substitute(&json!({"slug": p.slug, "extra": p.opts}), params);
                let mut o = match p.opts.as_ref().map(|v| substitute(v, params)) {
                    Some(Value::Object(m)) => m,
                    _ => Map::new(),
                };
                if p.slug.is_some() {
                    o.insert("slug".into(), opts["slug"].clone());
                }
                // `$param` placeholders in the type (e.g. "plugin:shop/products/$slug") use route params
                let ty = p.ty.as_ref().map(|t| {
                    params.iter().fold(t.clone(), |acc, (k, v)| acc.replace(&format!("${k}"), v))
                });
                let q = DataQuery::new(&p.op, ty.as_deref(), Value::Object(o));
                self.load_into(&mut cache, q, scope).await;
            }
        }

        let request = json!({"path": path, "params": params, "query": query});
        let user_ctx = user.map(|u| json!({"id": u.id, "email": u.email, "display_name": u.display_name, "roles": u.roles}));
        let props = json!({"params": params, "query": query, "path": path});

        let mut out = None;
        for pass in 0..MAX_RENDER_PASSES {
            let ctx = json!({"fields": fields, "data": cache, "request": request, "site": site, "user": user_ctx});
            let o = self
                .engine
                .render(SsrRequest { theme_dir: theme.dir.clone(), page: page.to_string(), props: props.clone(), ctx })
                .await?;
            let missing: Vec<DataQuery> = o.misses.iter().filter(|m| !cache.contains_key(&m.key)).cloned().collect();
            if missing.is_empty() || pass == MAX_RENDER_PASSES - 1 {
                out = Some(o);
                break;
            }
            for q in missing {
                self.load_into(&mut cache, q, scope).await;
            }
        }
        let out = out.unwrap();

        if let Some(loc) = out.response.redirect.clone() {
            return Ok(Rendered { status: out.response.status.unwrap_or(302), redirect: Some(loc), html: String::new(), cacheable: false });
        }
        let status = out.response.status.unwrap_or(200);
        let hydration = json!({"props": props, "fields": fields, "data": cache, "request": request, "site": site});
        let html = build_html(theme, page, &out.head, &out.body, &hydration, preview);
        Ok(Rendered { status, redirect: None, html, cacheable: status == 200 && !preview && user.is_none() })
    }

    async fn load_into(&self, cache: &mut Map<String, Value>, q: DataQuery, scope: DataScope) {
        let v = match data::run_query(&self.app.pool, &self.providers, &q, scope).await {
            Ok(v) => v,
            Err(e) => {
                tracing::warn!(query = %q.key, error = %e, "theme data query failed");
                Value::Null
            }
        };
        cache.insert(q.key, v);
    }

    // ---------- static generation ----------
    /// Render every static route (enumerating slugs for parameterised ones),
    /// warm the page cache and write HTML to `DATA_DIR/static/<theme>/`.
    pub async fn generate_static(&self, theme: &ThemeInfo) -> anyhow::Result<Vec<String>> {
        let mut paths: Vec<String> = vec![];
        for r in theme.manifest.routes.iter().filter(|r| r.is_static) {
            if !r.pattern.contains(':') {
                paths.push(r.pattern.clone());
                continue;
            }
            // one param route: enumerate slugs of the preloaded content type
            let ty = r.preload.iter().find(|p| p.op == "get").and_then(|p| p.ty.clone());
            let Some(ty) = ty else { continue };
            let slugs: Vec<String> = sqlx::query_scalar(
                "SELECT slug FROM content WHERE content_type = $1 AND status = 'published' AND (published_at IS NULL OR published_at <= $2)",
            )
            .bind(&ty)
            .bind(cms_core::db::now())
            .fetch_all(&self.app.pool)
            .await?;
            for s in slugs {
                let name = r.pattern.split('/').find(|x| x.starts_with(':')).unwrap_or(":slug");
                paths.push(r.pattern.replace(name, &s));
            }
        }
        let root = self.app.config.data_dir.join("static").join(&theme.manifest.id);
        let _ = std::fs::remove_dir_all(&root);
        let mut done = vec![];
        for p in paths {
            let r = self.render_path(theme, &p, &HashMap::new(), None, false).await?;
            if r.status != 200 {
                continue;
            }
            let file = static_file(&root, &p);
            if let Some(parent) = file.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&file, &r.html)?;
            self.cache.write().await.insert(cache_key(&p, &HashMap::new()), CachedPage { status: 200, html: Arc::new(r.html) });
            done.push(p);
        }
        Ok(done)
    }

    /// Serve a public request, consulting/filling the page cache.
    pub async fn serve(&self, path: &str, query: &HashMap<String, String>, user: Option<CurrentUser>) -> Response {
        let Some(theme) = self.active_theme().await else {
            return (axum::http::StatusCode::SERVICE_UNAVAILABLE, "no active theme").into_response();
        };
        let preview = query.get("preview").or_else(|| query.get("fuse_preview")).map(|v| v == "draft").unwrap_or(false);
        if preview && !user.as_ref().map(|u| u.can("themes.manage")).unwrap_or(false) {
            return (axum::http::StatusCode::FORBIDDEN, "preview requires themes.manage").into_response();
        }
        let anonymous = user.is_none() && !preview;
        let key = cache_key(path, query);
        let is_static = theme.manifest.match_route(path).map(|(r, _)| r.is_static).unwrap_or(false);
        if anonymous && is_static {
            if let Some(c) = self.cache.read().await.get(&key).cloned() {
                return html_response(c.status, (*c.html).clone(), "HIT", true, preview);
            }
        }
        match self.render_path(&theme, path, query, user.as_ref(), preview).await {
            Ok(r) => {
                if let Some(loc) = r.redirect {
                    return Response::builder()
                        .status(r.status)
                        .header("location", loc)
                        .body(axum::body::Body::empty())
                        .unwrap();
                }
                if r.cacheable && is_static {
                    self.cache.write().await.insert(key, CachedPage { status: r.status, html: Arc::new(r.html.clone()) });
                }
                html_response(r.status, r.html, "MISS", r.cacheable && is_static, preview)
            }
            Err(e) => {
                tracing::error!(error = %e, path, "theme render failed");
                let detail = if preview { format!("<pre>{}</pre>", escape_html(&e.to_string())) } else { String::new() };
                html_response(500, format!("<!doctype html><title>Error</title><h1>Something went wrong</h1>{detail}"), "BYPASS", false, preview)
            }
        }
    }
}

/// Compile a theme directory with build.mjs (next to the SSR worker). Returns the build output.
async fn build_dir(dir: &Path) -> anyhow::Result<String> {
    let script = NodeSsrEngine::locate_script().with_file_name("build.mjs");
    let node = std::env::var("FUSE_NODE").unwrap_or_else(|_| "node".into());
    let run = tokio::process::Command::new(node).arg(script).arg(dir).kill_on_drop(true).output();
    let out = tokio::time::timeout(std::time::Duration::from_secs(300), run)
        .await
        .map_err(|_| anyhow::anyhow!("theme build timed out after 5 minutes"))??;
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    if !out.status.success() {
        anyhow::bail!("theme build failed:\n{text}");
    }
    Ok(text)
}

fn static_file(root: &Path, path: &str) -> PathBuf {
    let rel: PathBuf = path.split('/').filter(|s| !s.is_empty() && *s != "..").collect();
    root.join(rel).join("index.html")
}

pub fn cache_key(path: &str, query: &HashMap<String, String>) -> String {
    let mut q: Vec<_> = query.iter().collect();
    q.sort();
    format!("{}?{}", path.trim_end_matches('/'), q.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("&"))
}

fn html_response(status: u16, html: String, cache: &str, cacheable: bool, preview: bool) -> Response {
    let cc = if preview {
        "no-store"
    } else if cacheable {
        "public, max-age=60, stale-while-revalidate=300"
    } else {
        "no-cache"
    };
    Response::builder()
        .status(status)
        .header("content-type", "text/html; charset=utf-8")
        .header("cache-control", cc)
        .header("x-fuse-cache", cache)
        .body(axum::body::Body::from(html))
        .unwrap()
}

pub fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Safe for embedding in a `<script type="application/json">` block.
pub fn json_for_script(v: &Value) -> String {
    serde_json::to_string(v).unwrap_or_else(|_| "{}".into()).replace('<', "\\u003c").replace('\u{2028}', "\\u2028").replace('\u{2029}', "\\u2029")
}

fn build_html(theme: &ThemeInfo, page: &str, head: &str, body: &str, hydration: &Value, preview: bool) -> String {
    let id = &theme.manifest.id;
    let hash = theme.build_info().and_then(|b| b["hash"].as_str().map(String::from)).unwrap_or_default();
    let mut links = String::new();
    for css in &theme.manifest.stylesheets {
        let href = format!("{ASSET_PREFIX}/{id}/assets/{css}");
        if !head.contains(&href) {
            links.push_str(&format!("<link rel=\"stylesheet\" href=\"{href}?v={hash}\">"));
        }
    }
    let preview_tags = if preview {
        "<meta name=\"robots\" content=\"noindex\"><script>addEventListener('message',function(e){if(e.data&&e.data.type==='fuse:refresh')location.reload()})</script>"
    } else {
        ""
    };
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">{head}{links}{preview_tags}</head><body><div id=\"app\">{body}</div>\
         <script id=\"__CMS_DATA__\" type=\"application/json\">{data}</script>\
         <script type=\"module\" src=\"{ASSET_PREFIX}/{id}/client/{page}.js?v={hash}\"></script></body></html>",
        data = json_for_script(hydration),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_script_escapes() {
        let s = json_for_script(&json!({"a": "</script><b>"}));
        assert!(!s.contains("</script>"));
        let back: Value = serde_json::from_str(&s).unwrap();
        assert_eq!(back["a"], "</script><b>");
    }

    #[test]
    fn cache_keys_are_order_independent() {
        let mut a = HashMap::new();
        a.insert("b".to_string(), "2".to_string());
        a.insert("a".to_string(), "1".to_string());
        assert_eq!(cache_key("/blog/", &a), "/blog?a=1&b=2");
    }
}
