//! The `cms` global exposed to Lua plugins. Every function checks the plugin's declared
//! capabilities at call time, so the manifest is enforced at runtime and not just trusted.
use crate::entity::EntityDef;
use crate::runtime::{JobDef, PluginCtx, RouteDef};
use mlua::{Function, Lua, LuaSerdeExt, MultiValue, Table, Value as LV};
use serde_json::{Map, Number, Value};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

type R<T> = mlua::Result<T>;

fn rt(msg: impl Into<String>) -> mlua::Error {
    mlua::Error::runtime(msg.into())
}

// ---------------------------------------------------------------- JSON <-> Lua

pub fn json_to_lua(lua: &Lua, v: &Value) -> R<LV> {
    Ok(match v {
        Value::Null => LV::Nil,
        Value::Bool(b) => LV::Boolean(*b),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                LV::Integer(i)
            } else {
                LV::Number(n.as_f64().unwrap_or(0.0))
            }
        }
        Value::String(s) => LV::String(lua.create_string(s)?),
        Value::Array(a) => {
            let t = lua.create_table()?;
            for (i, x) in a.iter().enumerate() {
                t.raw_set(i + 1, json_to_lua(lua, x)?)?;
            }
            t.set_metatable(Some(lua.array_metatable()));
            LV::Table(t)
        }
        Value::Object(m) => {
            let t = lua.create_table()?;
            for (k, x) in m {
                let lv = json_to_lua(lua, x)?;
                if !matches!(lv, LV::Nil) {
                    t.raw_set(k.as_str(), lv)?;
                }
            }
            LV::Table(t)
        }
    })
}

pub fn lua_to_json(lua: &Lua, v: LV) -> R<Value> {
    to_json(lua, &v, 0)
}

fn to_json(lua: &Lua, v: &LV, depth: usize) -> R<Value> {
    if depth > 64 {
        return Err(rt("value nested too deeply (or cyclic)"));
    }
    Ok(match v {
        LV::Nil => Value::Null,
        LV::Boolean(b) => Value::Bool(*b),
        LV::Integer(i) => Value::Number((*i).into()),
        LV::Number(f) => {
            if f.is_finite() && f.fract() == 0.0 && f.abs() < 1e15 {
                Value::Number((*f as i64).into())
            } else {
                Number::from_f64(*f).map(Value::Number).unwrap_or(Value::Null)
            }
        }
        LV::String(s) => Value::String(s.to_str()?.to_string()),
        LV::Table(t) => {
            let is_arr_meta = t.metatable().map(|m| m == lua.array_metatable()).unwrap_or(false);
            let len = t.raw_len();
            let mut count = 0usize;
            let mut sequence = true;
            for pair in t.clone().pairs::<LV, LV>() {
                let (k, _) = pair?;
                count += 1;
                match k {
                    LV::Integer(i) if i >= 1 && (i as usize) <= len => {}
                    _ => sequence = false,
                }
            }
            if (sequence && count == len && len > 0) || (is_arr_meta && count == len) {
                let mut out = Vec::with_capacity(len);
                for i in 1..=len {
                    out.push(to_json(lua, &t.raw_get::<LV>(i)?, depth + 1)?);
                }
                Value::Array(out)
            } else {
                let mut m = Map::new();
                for pair in t.clone().pairs::<LV, LV>() {
                    let (k, val) = pair?;
                    let key = match k {
                        LV::String(s) => s.to_str()?.to_string(),
                        LV::Integer(i) => i.to_string(),
                        LV::Number(f) => f.to_string(),
                        _ => continue,
                    };
                    if matches!(val, LV::Function(_) | LV::Thread(_) | LV::UserData(_) | LV::LightUserData(_) | LV::Nil) {
                        continue;
                    }
                    m.insert(key, to_json(lua, &val, depth + 1)?);
                }
                Value::Object(m)
            }
        }
        LV::LightUserData(_) => Value::Null,
        _ => return Err(rt("value cannot be converted to JSON")),
    })
}

// ---------------------------------------------------------------- helpers

fn need(ctx: &PluginCtx, cap: &str) -> R<()> {
    if ctx.caps.contains(cap) {
        Ok(())
    } else {
        Err(rt(format!("permission denied: plugin '{}' lacks capability '{}'", ctx.id, cap)))
    }
}

fn need_loading(ctx: &PluginCtx, what: &str) -> R<()> {
    if ctx.loading.load(Ordering::SeqCst) {
        Ok(())
    } else {
        Err(rt(format!("{what} can only be called while the plugin is loading")))
    }
}

fn store_handler(lua: &Lua, ctx: &PluginCtx, f: Function) -> R<String> {
    let id = format!("h{}", ctx.next_id.fetch_add(1, Ordering::SeqCst));
    let handlers: Table = lua.named_registry_value("fuse_handlers")?;
    handlers.set(id.as_str(), f)?;
    Ok(id)
}

fn table_json(lua: &Lua, t: Table) -> R<Value> {
    lua_to_json(lua, LV::Table(t))
}

/// Normalize a plugin route path: leading slash, no trailing slash, optional leading `/api` stripped
/// (all routes are served under `/api/p/<plugin_id>`).
pub fn normalize_route_path(p: &str) -> Result<String, String> {
    if !p.starts_with('/') {
        return Err("route path must start with '/'".into());
    }
    if !p.chars().all(|c| c.is_ascii_alphanumeric() || "/_-.:*".contains(c)) || p.contains("//") || p.contains("..") {
        return Err(format!("invalid route path '{p}'"));
    }
    let mut s = p.to_string();
    if s == "/api" {
        s = "/".into();
    } else if let Some(rest) = s.strip_prefix("/api/") {
        s = format!("/{rest}");
    }
    if s.len() > 1 && s.ends_with('/') {
        s.pop();
    }
    Ok(s)
}

// ---------------------------------------------------------------- install

pub fn install(lua: &Lua, ctx: &Arc<PluginCtx>) -> R<()> {
    let cms = lua.create_table()?;
    cms.set("plugin_id", ctx.id.clone())?;
    cms.set("version", env!("CARGO_PKG_VERSION"))?;
    install_routes(lua, &cms, ctx)?;
    install_entities(lua, &cms, ctx)?;
    install_events_jobs(lua, &cms, ctx)?;
    install_registrations(lua, &cms, ctx)?;
    install_settings(lua, &cms, ctx)?;
    install_log(lua, &cms, ctx)?;
    crate::http::install(lua, &cms, ctx)?;
    install_json(lua, &cms)?;
    lua.globals().set("cms", cms)?;
    install_require(lua, ctx)?;
    Ok(())
}

fn install_require(lua: &Lua, ctx: &Arc<PluginCtx>) -> R<()> {
    let loaded = lua.create_table()?;
    lua.set_named_registry_value("fuse_loaded", loaded)?;
    let dir = ctx.dir.clone();
    let c = ctx.clone();
    let f = lua.create_function(move |lua, name: String| {
        let loaded: Table = lua.named_registry_value("fuse_loaded")?;
        if let LV::Nil = loaded.get::<LV>(name.as_str())? {
        } else {
            return loaded.get::<LV>(name.as_str());
        }
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || "_.-/".contains(c)) || name.contains("..") || name.starts_with('/') {
            return Err(rt(format!("invalid module name '{name}'")));
        }
        let rel = name.replace('.', "/");
        let path = dir.join(format!("{rel}.lua"));
        let canon = path.canonicalize().map_err(|_| rt(format!("module '{name}' not found")))?;
        let root = dir.canonicalize().map_err(|e| rt(e.to_string()))?;
        if !canon.starts_with(&root) {
            return Err(rt("module outside plugin directory"));
        }
        let src = std::fs::read_to_string(&canon).map_err(|e| rt(e.to_string()))?;
        // Allow registration calls from required modules during load.
        let _ = &c;
        let v: LV = lua.load(&src).set_name(format!("@{name}.lua")).set_mode(mlua::ChunkMode::Text).call(())?;
        let v = if let LV::Nil = v { LV::Boolean(true) } else { v };
        loaded.set(name.as_str(), v.clone())?;
        Ok(v)
    })?;
    lua.globals().set("require", f)
}

fn install_json(lua: &Lua, cms: &Table) -> R<()> {
    let j = lua.create_table()?;
    j.set(
        "array",
        lua.create_function(|lua, t: Option<Table>| {
            let t = match t {
                Some(t) => t,
                None => lua.create_table()?,
            };
            t.set_metatable(Some(lua.array_metatable()));
            Ok(t)
        })?,
    )?;
    j.set(
        "encode",
        lua.create_function(|lua, v: LV| {
            let j = lua_to_json(lua, v)?;
            Ok(j.to_string())
        })?,
    )?;
    j.set(
        "decode",
        lua.create_function(|lua, s: String| {
            let v: Value = serde_json::from_str(&s).map_err(|e| rt(format!("invalid json: {e}")))?;
            json_to_lua(lua, &v)
        })?,
    )?;
    cms.set("json", j)
}

// ---------------------------------------------------------------- routes

fn register_route(lua: &Lua, ctx: &PluginCtx, method: &str, path: &str, permission: Option<String>, auth: bool, f: Function) -> R<()> {
    need(ctx, "routes.register")?;
    need_loading(ctx, "cms.routes.register")?;
    let method = method.to_ascii_uppercase();
    if !["GET", "POST", "PUT", "PATCH", "DELETE"].contains(&method.as_str()) {
        return Err(rt(format!("unsupported method '{method}'")));
    }
    let path = normalize_route_path(path).map_err(rt)?;
    let reg = ctx.registry.lock().unwrap();
    if reg.routes.iter().any(|r| r.method == method && r.path == path) {
        return Err(rt(format!("route {method} {path} already registered by this plugin")));
    }
    drop(reg);
    let handler_id = store_handler(lua, ctx, f)?;
    ctx.registry.lock().unwrap().routes.push(RouteDef { method, path, permission, auth, handler_id });
    Ok(())
}

fn install_routes(lua: &Lua, cms: &Table, ctx: &Arc<PluginCtx>) -> R<()> {
    let routes = lua.create_table()?;
    {
        let c = ctx.clone();
        routes.set(
            "register",
            lua.create_function(move |lua, def: Table| {
                let method: String = def.get("method").unwrap_or_else(|_| "GET".into());
                let path: String = def.get("path")?;
                let permission: Option<String> = def.get("permission")?;
                let auth: bool = def.get::<Option<bool>>("auth")?.unwrap_or(false);
                let handler: Function = def.get("handler")?;
                register_route(lua, &c, &method, &path, permission, auth, handler)
            })?,
        )?;
    }
    for m in ["get", "post", "put", "patch", "delete"] {
        let c = ctx.clone();
        routes.set(
            m,
            lua.create_function(move |lua, (path, a, b): (String, LV, Option<LV>)| {
                let (opts, f) = match (a, b) {
                    (LV::Function(f), None) => (None, f),
                    // handler first, options last: cms.routes.post(path, handler, { permission = ... })
                    (LV::Function(f), Some(LV::Table(t))) => (Some(t), f),
                    (LV::Table(t), Some(LV::Function(f))) => (Some(t), f),
                    _ => return Err(rt("usage: cms.routes.<method>(path, [options], handler)")),
                };
                let (perm, auth) = match opts {
                    Some(t) => (t.get::<Option<String>>("permission")?, t.get::<Option<bool>>("auth")?.unwrap_or(false)),
                    None => (None, false),
                };
                register_route(lua, &c, m, &path, perm, auth, f)
            })?,
        )?;
    }
    cms.set("routes", routes)
}

// ---------------------------------------------------------------- entities / db

fn run_db(ctx: &PluginCtx, sql: String, binds: Vec<Option<String>>) -> R<Vec<Value>> {
    let host = ctx.host.as_ref().ok_or_else(|| rt("database is not available"))?;
    let pool = host.pool.clone();
    let dur = ctx.exec.remaining().max(Duration::from_millis(250));
    let res = host.handle.block_on(async move {
        tokio::time::timeout(dur, async move {
            let mut q = sqlx::query_scalar::<_, Value>(&sql);
            for b in binds {
                q = q.bind(b);
            }
            q.fetch_all(&pool).await
        })
        .await
    });
    match res {
        Err(_) => Err(rt("database query timed out")),
        Ok(Err(sqlx::Error::Database(d))) if d.is_unique_violation() => Err(rt("unique constraint violation")),
        Ok(Err(e)) => {
            tracing::warn!(plugin = %ctx.id, error = %e, "plugin db error");
            Err(rt("database error"))
        }
        Ok(Ok(rows)) => Ok(rows),
    }
}

fn entity(ctx: &PluginCtx, name: &str) -> R<EntityDef> {
    ctx.registry
        .lock()
        .unwrap()
        .entities
        .iter()
        .find(|e| e.name == name)
        .cloned()
        .ok_or_else(|| rt(format!("unknown entity '{name}' (register it with cms.entities.register)")))
}

fn install_entities(lua: &Lua, cms: &Table, ctx: &Arc<PluginCtx>) -> R<()> {
    let entities = lua.create_table()?;
    {
        let c = ctx.clone();
        entities.set(
            "register",
            lua.create_function(move |lua, def: Table| {
                need(&c, "database.write")?;
                need_loading(&c, "cms.entities.register")?;
                let j = table_json(lua, def)?;
                let e = EntityDef::from_value(&c.id, j).map_err(rt)?;
                let mut reg = c.registry.lock().unwrap();
                if reg.entities.iter().any(|x| x.name == e.name) {
                    return Err(rt(format!("entity '{}' already registered", e.name)));
                }
                reg.entities.push(e);
                Ok(())
            })?,
        )?;
    }
    cms.set("entities", entities)?;

    let db = lua.create_table()?;
    let meta = lua.create_table()?;
    {
        let c = ctx.clone();
        meta.set(
            "__index",
            lua.create_function(move |lua, (_t, key): (LV, String)| {
                let ent = entity(&c, &key)?;
                make_entity_api(lua, &c, ent)
            })?,
        )?;
    }
    db.set_metatable(Some(meta));
    cms.set("db", db)
}

fn make_entity_api(lua: &Lua, ctx: &Arc<PluginCtx>, ent: EntityDef) -> R<Table> {
    let t = lua.create_table()?;
    let name = ent.name.clone();
    macro_rules! op {
        ($lname:expr, $cap:expr, |$lua:ident, $c:ident, $e:ident, $args:ident| $body:expr) => {{
            let $c = ctx.clone();
            let n = name.clone();
            t.set(
                $lname,
                lua.create_function(move |$lua, $args: MultiValue| {
                    need(&$c, $cap)?;
                    let $e = entity(&$c, &n)?;
                    $body
                })?,
            )?;
        }};
    }
    fn arg(lua: &Lua, args: &MultiValue, i: usize) -> R<Value> {
        match args.get(i) {
            Some(v) => lua_to_json(lua, v.clone()),
            None => Ok(Value::Null),
        }
    }
    fn obj(v: Value, what: &str) -> R<Map<String, Value>> {
        match v {
            Value::Object(m) => Ok(m),
            Value::Null => Ok(Map::new()),
            _ => Err(rt(format!("{what} must be a table"))),
        }
    }
    fn rows_to_lua(lua: &Lua, rows: Vec<Value>) -> R<LV> {
        json_to_lua(lua, &Value::Array(rows))
    }
    fn first(lua: &Lua, rows: Vec<Value>) -> R<LV> {
        match rows.into_iter().next() {
            Some(r) => json_to_lua(lua, &r),
            None => Ok(LV::Nil),
        }
    }
    op!("create", "database.write", |lua, c, e, args| {
        let data = obj(arg(lua, &args, 0)?, "data")?;
        let (sql, binds) = e.insert_sql(&data).map_err(rt)?;
        first(lua, run_db(&c, sql, binds)?)
    });
    op!("find_many", "database.read", |lua, c, e, args| {
        let (sql, binds) = e.select_sql(&arg(lua, &args, 0)?, false).map_err(rt)?;
        rows_to_lua(lua, run_db(&c, sql, binds)?)
    });
    op!("find_one", "database.read", |lua, c, e, args| {
        let opts = arg(lua, &args, 0)?;
        let (sql, binds) = if opts.is_object() && opts.get("where").is_some() || opts.is_null() {
            e.select_sql(&opts, true).map_err(rt)?
        } else if opts.is_object() {
            // shorthand: find_one({title = "x"}) == find_one({where = {...}})
            e.select_sql(&serde_json::json!({ "where": opts }), true).map_err(rt)?
        } else {
            e.find_by_id_sql(&opts).map_err(rt)?
        };
        first(lua, run_db(&c, sql, binds)?)
    });
    op!("find_by_id", "database.read", |lua, c, e, args| {
        let (sql, binds) = e.find_by_id_sql(&arg(lua, &args, 0)?).map_err(rt)?;
        first(lua, run_db(&c, sql, binds)?)
    });
    op!("count", "database.read", |lua, c, e, args| {
        let (sql, binds) = e.count_sql(&arg(lua, &args, 0)?).map_err(rt)?;
        let rows = run_db(&c, sql, binds)?;
        Ok(rows.first().and_then(|r| r.get("count")).and_then(|n| n.as_i64()).map(LV::Integer).unwrap_or(LV::Integer(0)))
    });
    op!("update", "database.write", |lua, c, e, args| {
        let data = obj(arg(lua, &args, 1)?, "data")?;
        let (sql, binds) = e.update_sql(&arg(lua, &args, 0)?, &data).map_err(rt)?;
        first(lua, run_db(&c, sql, binds)?)
    });
    op!("delete", "database.write", |lua, c, e, args| {
        let (sql, binds) = e.delete_sql(&arg(lua, &args, 0)?).map_err(rt)?;
        Ok(LV::Boolean(!run_db(&c, sql, binds)?.is_empty()))
    });
    Ok(t)
}

// ---------------------------------------------------------------- events & jobs

const RESERVED_EVENT_PREFIXES: &[&str] = &["user", "content", "media", "plugin", "theme", "auth", "role", "system", "core", "job"];

pub fn emit_allowed(plugin_id: &str, name: &str) -> bool {
    let first = name.split('.').next().unwrap_or("");
    name.contains('.') && (first == plugin_id || !RESERVED_EVENT_PREFIXES.contains(&first))
}

fn install_events_jobs(lua: &Lua, cms: &Table, ctx: &Arc<PluginCtx>) -> R<()> {
    let events = lua.create_table()?;
    {
        let c = ctx.clone();
        events.set(
            "on",
            lua.create_function(move |lua, (name, f): (String, Function)| {
                need(&c, "events.subscribe")?;
                need_loading(&c, "cms.events.on")?;
                let id = store_handler(lua, &c, f)?;
                c.registry.lock().unwrap().events.push((name, id));
                Ok(())
            })?,
        )?;
    }
    {
        let c = ctx.clone();
        events.set(
            "emit",
            lua.create_function(move |lua, (name, payload): (String, LV)| {
                if !c.caps.contains("events.emit") && !c.caps.contains("events.subscribe") {
                    return Err(rt(format!("permission denied: plugin '{}' lacks capability 'events.emit'", c.id)));
                }
                if !emit_allowed(&c.id, &name) {
                    return Err(rt(format!("plugin '{}' may not emit reserved/undotted event '{name}'", c.id)));
                }
                let payload = lua_to_json(lua, payload)?;
                if let Some(h) = &c.host {
                    (h.emit)(&name, payload);
                }
                Ok(())
            })?,
        )?;
    }
    cms.set("events", events)?;

    let jobs = lua.create_table()?;
    {
        let c = ctx.clone();
        jobs.set(
            "register",
            lua.create_function(move |lua, def: Table| {
                need(&c, "jobs.register")?;
                need_loading(&c, "cms.jobs.register")?;
                let id: String = def.get("id")?;
                let schedule: String = def.get("schedule")?;
                let handler: Function = def.get("handler")?;
                crate::jobs::parse_schedule(&schedule).map_err(rt)?;
                if !crate::entity::valid_ident(&id.replace('-', "_")) {
                    return Err(rt(format!("invalid job id '{id}'")));
                }
                if c.registry.lock().unwrap().jobs.iter().any(|j| j.id == id) {
                    return Err(rt(format!("job '{id}' already registered")));
                }
                let handler_id = store_handler(lua, &c, handler)?;
                c.registry.lock().unwrap().jobs.push(JobDef { id, schedule, handler_id });
                Ok(())
            })?,
        )?;
    }
    cms.set("jobs", jobs)
}

// ---------------------------------------------------------------- admin / ui / content types / permissions

fn install_registrations(lua: &Lua, cms: &Table, ctx: &Arc<PluginCtx>) -> R<()> {
    let admin = lua.create_table()?;
    macro_rules! reg_list {
        ($tbl:expr, $lname:expr, $cap:expr, $field:ident, $what:expr) => {{
            let c = ctx.clone();
            $tbl.set(
                $lname,
                lua.create_function(move |lua, def: Table| {
                    need(&c, $cap)?;
                    need_loading(&c, $what)?;
                    let mut j = table_json(lua, def)?;
                    if let Value::Object(m) = &mut j {
                        m.insert("plugin".into(), Value::String(c.id.clone()));
                    }
                    c.registry.lock().unwrap().$field.push(j);
                    Ok(())
                })?,
            )?;
        }};
    }
    reg_list!(admin, "register_page", "admin.register", pages, "cms.admin.register_page");
    reg_list!(admin, "register_navigation", "admin.register", nav, "cms.admin.register_navigation");
    reg_list!(admin, "register_widget", "admin.register", widgets, "cms.admin.register_widget");
    cms.set("admin", admin)?;

    let ui = lua.create_table()?;
    reg_list!(ui, "register_component", "admin.register", components, "cms.ui.register_component");
    cms.set("ui", ui)?;

    let ct = lua.create_table()?;
    reg_list!(ct, "register", "content.register", content_types, "cms.content_types.register");
    cms.set("content_types", ct)?;

    let perms = lua.create_table()?;
    {
        let c = ctx.clone();
        perms.set(
            "register",
            lua.create_function(move |_, (name, desc): (LV, Option<String>)| {
                need_loading(&c, "cms.permissions.register")?;
                let (name, desc) = match name {
                    LV::String(s) => (s.to_str()?.to_string(), desc.unwrap_or_default()),
                    LV::Table(t) => (t.get::<String>("name")?, t.get::<Option<String>>("description")?.unwrap_or_default()),
                    _ => return Err(rt("usage: cms.permissions.register(name, description)")),
                };
                if name.is_empty() || name.len() > 100 || !name.chars().all(|c| c.is_ascii_alphanumeric() || "._-:".contains(c)) {
                    return Err(rt(format!("invalid permission name '{name}'")));
                }
                c.registry.lock().unwrap().permissions.push((name, desc));
                Ok(())
            })?,
        )?;
    }
    cms.set("permissions", perms)?;

    let roles = lua.create_table()?;
    {
        let c = ctx.clone();
        roles.set(
            "grant",
            lua.create_function(move |lua, (role, perms): (String, LV)| {
                need_loading(&c, "cms.roles.grant")?;
                let list: Vec<String> = match perms {
                    LV::String(s) => vec![s.to_str()?.to_string()],
                    LV::Table(t) => match lua_to_json(lua, LV::Table(t))? {
                        Value::Array(a) => a.into_iter().filter_map(|x| x.as_str().map(String::from)).collect(),
                        _ => return Err(rt("perms must be a string or list")),
                    },
                    _ => return Err(rt("perms must be a string or list")),
                };
                let mut reg = c.registry.lock().unwrap();
                let own: Vec<&String> = reg.permissions.iter().map(|(n, _)| n).collect();
                if !c.caps.contains("roles.grant") && list.iter().any(|p| !own.contains(&p)) {
                    return Err(rt(format!(
                        "permission denied: plugin '{}' may only grant permissions it registered itself (needs 'roles.grant')",
                        c.id
                    )));
                }
                reg.grants.push((role, list));
                Ok(())
            })?,
        )?;
    }
    cms.set("roles", roles)
}

// ---------------------------------------------------------------- settings

/// Settings live in the core `settings` table; keys are namespaced by plugin id.
pub fn setting_key(plugin_id: &str, key: &str) -> String {
    if key.starts_with(&format!("{plugin_id}.")) { key.to_string() } else { format!("{plugin_id}.{key}") }
}

fn install_settings(lua: &Lua, cms: &Table, ctx: &Arc<PluginCtx>) -> R<()> {
    let s = lua.create_table()?;
    {
        let c = ctx.clone();
        s.set(
            "register",
            lua.create_function(move |lua, def: Table| {
                need_loading(&c, "cms.settings.register")?;
                let j = table_json(lua, def)?;
                if j.get("key").and_then(|k| k.as_str()).map(|k| k.is_empty() || k.len() > 128).unwrap_or(true) {
                    return Err(rt("setting needs a 'key'"));
                }
                c.registry.lock().unwrap().settings.push(j);
                Ok(())
            })?,
        )?;
    }
    fn default_for(c: &PluginCtx, key: &str) -> Option<Value> {
        c.registry
            .lock()
            .unwrap()
            .settings
            .iter()
            .find(|s| s.get("key").and_then(|k| k.as_str()) == Some(key))
            .and_then(|s| s.get("default").cloned())
    }
    {
        let c = ctx.clone();
        s.set(
            "get",
            lua.create_function(move |lua, key: String| {
                let stored: Option<Value> = if let Some(h) = &c.host {
                    let pool = h.pool.clone();
                    let k = setting_key(&c.id, &key);
                    h.handle
                        .block_on(async move {
                            sqlx::query_scalar::<_, Value>("SELECT value FROM settings WHERE key = $1")
                                .bind(k)
                                .fetch_optional(&pool)
                                .await
                        })
                        .map_err(|e| {
                            tracing::warn!(plugin = %c.id, error = %e, "settings read failed");
                            rt("settings unavailable")
                        })?
                } else {
                    c.mem_settings.lock().unwrap().get(&key).cloned()
                };
                match stored.or_else(|| default_for(&c, &key)) {
                    Some(v) => json_to_lua(lua, &v),
                    None => Ok(LV::Nil),
                }
            })?,
        )?;
    }
    {
        let c = ctx.clone();
        s.set(
            "set",
            lua.create_function(move |lua, (key, val): (String, LV)| {
                if !c.registry.lock().unwrap().settings.iter().any(|s| s.get("key").and_then(|k| k.as_str()) == Some(&key)) {
                    return Err(rt(format!("setting '{key}' is not registered")));
                }
                let v = lua_to_json(lua, val)?;
                if let Some(h) = &c.host {
                    let pool = h.pool.clone();
                    let (k, vv) = (setting_key(&c.id, &key), v);
                    h.handle
                        .block_on(async move {
                            sqlx::query(
                                "INSERT INTO settings (key, value) VALUES ($1, $2) \
                                 ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value, updated_at = now()",
                            )
                            .bind(k)
                            .bind(vv)
                            .execute(&pool)
                            .await
                        })
                        .map_err(|e| {
                            tracing::warn!(plugin = %c.id, error = %e, "settings write failed");
                            rt("settings unavailable")
                        })?;
                } else {
                    c.mem_settings.lock().unwrap().insert(key, v);
                }
                Ok(())
            })?,
        )?;
    }
    cms.set("settings", s)
}

// ---------------------------------------------------------------- log

fn install_log(lua: &Lua, cms: &Table, ctx: &Arc<PluginCtx>) -> R<()> {
    let log = lua.create_table()?;
    for level in ["debug", "info", "warn", "error"] {
        let c = ctx.clone();
        log.set(
            level,
            lua.create_function(move |lua, args: MultiValue| {
                let mut parts = Vec::new();
                for a in args.iter() {
                    parts.push(match a {
                        LV::String(s) => s.to_string_lossy().to_string(),
                        LV::Table(_) => lua_to_json(lua, a.clone()).map(|j| j.to_string()).unwrap_or_else(|_| "<table>".into()),
                        other => lua.coerce_string(other.clone())?.map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| format!("{other:?}")),
                    });
                }
                let msg: String = parts.join(" ").chars().take(4000).collect();
                match level {
                    "debug" => tracing::debug!(plugin = %c.id, "{msg}"),
                    "info" => tracing::info!(plugin = %c.id, "{msg}"),
                    "warn" => tracing::warn!(plugin = %c.id, "{msg}"),
                    _ => tracing::error!(plugin = %c.id, "{msg}"),
                }
                Ok(())
            })?,
        )?;
    }
    cms.set("log", log.clone())?;
    // print() is replaced by an info log so naive plugins still work.
    let info: Function = log.get("info")?;
    lua.globals().set("print", info)
}
