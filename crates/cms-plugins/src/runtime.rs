//! Sandboxed Lua runtime for a single plugin: resource limits, handler registry, call helpers.
use crate::api;
use crate::entity::EntityDef;
use crate::manifest::Manifest;
use anyhow::{anyhow, Result};
use mlua::{HookTriggers, Lua, LuaOptions, LuaSerdeExt, StdLib, Table, VmState};
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct Limits {
    /// Max VM instructions per top-level call.
    pub max_instructions: i64,
    /// Max wall-clock per request/hook call.
    pub timeout: Duration,
    /// Max wall-clock per background job / lifecycle call.
    pub job_timeout: Duration,
    /// Max Lua heap.
    pub memory_bytes: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            max_instructions: 200_000_000,
            timeout: Duration::from_secs(10),
            job_timeout: Duration::from_secs(60),
            memory_bytes: 128 * 1024 * 1024,
        }
    }
}

/// Bridge to the host application (database, events). `None` in DB-less unit tests.
#[derive(Clone)]
pub struct Host {
    pub pool: cms_core::Pool,
    pub handle: tokio::runtime::Handle,
    pub emit: Arc<dyn Fn(&str, Value) + Send + Sync>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RouteDef {
    pub method: String,
    pub path: String,
    pub permission: Option<String>,
    pub auth: bool,
    #[serde(skip)]
    pub handler_id: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct JobDef {
    pub id: String,
    pub schedule: String,
    #[serde(skip)]
    pub handler_id: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Registry {
    pub routes: Vec<RouteDef>,
    #[serde(skip)]
    pub events: Vec<(String, String)>,
    pub jobs: Vec<JobDef>,
    pub entities: Vec<EntityDef>,
    pub permissions: Vec<(String, String)>,
    pub grants: Vec<(String, Vec<String>)>,
    pub settings: Vec<Value>,
    pub nav: Vec<Value>,
    pub pages: Vec<Value>,
    pub widgets: Vec<Value>,
    pub components: Vec<Value>,
    pub content_types: Vec<Value>,
}

/// Shared per-plugin context captured by the `cms` API closures.
pub struct PluginCtx {
    pub id: String,
    pub dir: PathBuf,
    pub caps: BTreeSet<String>,
    pub registry: Mutex<Registry>,
    pub loading: AtomicBool,
    pub host: Option<Host>,
    pub next_id: AtomicU64,
    pub mem_settings: Mutex<HashMap<String, Value>>,
    pub exec: Arc<ExecState>,
}

pub struct ExecState {
    budget: AtomicI64,
    deadline: Mutex<Instant>,
}

impl ExecState {
    fn arm(&self, instr: i64, timeout: Duration) {
        self.budget.store(instr, Ordering::SeqCst);
        *self.deadline.lock().unwrap() = Instant::now() + timeout;
    }
    pub fn remaining(&self) -> Duration {
        self.deadline.lock().unwrap().saturating_duration_since(Instant::now())
    }
}

const HOOK_STEP: u32 = 1000;

pub struct PluginRuntime {
    pub ctx: Arc<PluginCtx>,
    pub manifest: Manifest,
    lua: Mutex<Lua>,
    limits: Limits,
}

pub fn lua_err(e: mlua::Error) -> anyhow::Error {
    // Flatten nested callback errors into a readable message.
    anyhow!("{}", e.to_string().lines().next().unwrap_or("lua error"))
}

impl PluginRuntime {
    /// Build the sandbox and `cms` API. Does not execute the plugin's main file.
    pub fn new(manifest: Manifest, dir: PathBuf, host: Option<Host>, limits: Limits) -> Result<Arc<Self>> {
        let lua = Lua::new_with(
            StdLib::COROUTINE | StdLib::TABLE | StdLib::STRING | StdLib::UTF8 | StdLib::MATH,
            LuaOptions::default(),
        )
        .map_err(lua_err)?;
        lua.set_memory_limit(limits.memory_bytes).map_err(lua_err)?;

        let exec = Arc::new(ExecState { budget: AtomicI64::new(i64::MAX), deadline: Mutex::new(Instant::now() + Duration::from_secs(3600)) });
        {
            let exec = exec.clone();
            lua.set_hook(HookTriggers::new().every_nth_instruction(HOOK_STEP), move |_lua, _dbg| {
                if exec.budget.fetch_sub(HOOK_STEP as i64, Ordering::Relaxed) <= HOOK_STEP as i64 {
                    return Err(mlua::Error::runtime("instruction limit exceeded"));
                }
                if Instant::now() > *exec.deadline.lock().unwrap() {
                    return Err(mlua::Error::runtime("execution timeout exceeded"));
                }
                Ok(VmState::Continue)
            });
        }
        sandbox(&lua).map_err(lua_err)?;

        let ctx = Arc::new(PluginCtx {
            id: manifest.id.clone(),
            dir: dir.clone(),
            caps: manifest.capability_set(),
            registry: Mutex::new(Registry::default()),
            loading: AtomicBool::new(false),
            host,
            next_id: AtomicU64::new(1),
            mem_settings: Mutex::new(HashMap::new()),
            exec: exec.clone(),
        });
        lua.set_named_registry_value("fuse_handlers", lua.create_table().map_err(lua_err)?).map_err(lua_err)?;
        api::install(&lua, &ctx).map_err(lua_err)?;
        Ok(Arc::new(PluginRuntime { ctx, manifest, lua: Mutex::new(lua), limits }))
    }

    /// Run `f` against the Lua state with fresh limits. Blocking: call from `spawn_blocking`.
    pub fn with_lua<T>(&self, timeout: Duration, f: impl FnOnce(&Lua) -> mlua::Result<T>) -> Result<T> {
        let lua = self.lua.lock().map_err(|_| anyhow!("plugin runtime poisoned"))?;
        self.ctx.exec.arm(self.limits.max_instructions, timeout);
        let r = f(&lua).map_err(lua_err);
        // Disarm so idle state cannot trip (hook only fires while running anyway).
        r
    }

    pub fn timeout(&self) -> Duration {
        self.limits.timeout
    }
    pub fn job_timeout(&self) -> Duration {
        self.limits.job_timeout
    }

    /// Execute the plugin's main file (registration phase). Blocking.
    pub fn load_main(&self) -> Result<()> {
        let path = self.ctx.dir.join(&self.manifest.main);
        let src = std::fs::read_to_string(&path).map_err(|e| anyhow!("cannot read {}: {e}", self.manifest.main))?;
        self.exec_source(&src, &format!("@{}:{}", self.manifest.id, self.manifest.main))
    }

    /// Execute Lua source in registration mode. Blocking.
    pub fn exec_source(&self, src: &str, name: &str) -> Result<()> {
        self.ctx.loading.store(true, Ordering::SeqCst);
        let r = self.with_lua(self.limits.job_timeout, |lua| {
            lua.load(src).set_name(name).set_mode(mlua::ChunkMode::Text).exec()
        });
        self.ctx.loading.store(false, Ordering::SeqCst);
        r
    }

    /// Evaluate an expression/chunk returning JSON. Blocking (used in tests and tooling).
    pub fn eval_json(&self, src: &str) -> Result<Value> {
        self.with_lua(self.limits.timeout, |lua| {
            let v: mlua::Value = lua.load(src).set_mode(mlua::ChunkMode::Text).eval()?;
            lua.from_value(v)
        })
    }

    pub fn registry(&self) -> Registry {
        self.ctx.registry.lock().unwrap().clone()
    }

    /// Call a registered handler by id. Blocking.
    pub fn call_handler(&self, handler_id: &str, arg: Value, timeout: Duration) -> Result<Value> {
        self.with_lua(timeout, |lua| {
            let handlers: Table = lua.named_registry_value("fuse_handlers")?;
            let f: mlua::Function = handlers.get(handler_id)?;
            let a = api::json_to_lua(lua, &arg)?;
            let r: mlua::Value = f.call(a)?;
            api::lua_to_json(lua, r)
        })
    }

    /// Call a route handler with a request context object. Blocking.
    pub fn call_route(&self, handler_id: &str, req: Value) -> Result<Value> {
        self.with_lua(self.limits.timeout, |lua| {
            let handlers: Table = lua.named_registry_value("fuse_handlers")?;
            let f: mlua::Function = handlers.get(handler_id)?;
            let make_ctx: mlua::Function = lua.named_registry_value("fuse_make_ctx")?;
            let req_t = api::json_to_lua(lua, &req)?;
            let ctx: mlua::Value = make_ctx.call(req_t)?;
            let r: mlua::Value = f.call(ctx)?;
            api::lua_to_json(lua, r)
        })
    }

    /// Invoke `plugin.<name>(args...)` if defined. Returns Ok(false) if absent. Blocking.
    pub fn call_lifecycle(&self, name: &str, args: Vec<Value>) -> Result<bool> {
        self.with_lua(self.limits.job_timeout, |lua| {
            let plugin: mlua::Value = lua.globals().get("plugin")?;
            let mlua::Value::Table(t) = plugin else { return Ok(false) };
            let f: mlua::Value = t.get(name)?;
            let mlua::Value::Function(f) = f else { return Ok(false) };
            let largs = args.iter().map(|a| api::json_to_lua(lua, a)).collect::<mlua::Result<Vec<_>>>()?;
            f.call::<()>(mlua::MultiValue::from_iter(largs))?;
            Ok(true)
        })
    }

    /// Dispatch an event to this plugin's subscribers. Blocking. Returns list of handler errors.
    pub fn dispatch_event(&self, name: &str, payload: &Value) -> Vec<String> {
        let ids: Vec<String> = {
            let reg = self.ctx.registry.lock().unwrap();
            reg.events.iter().filter(|(ev, _)| event_matches(ev, name)).map(|(_, id)| id.clone()).collect()
        };
        let mut errs = Vec::new();
        for id in ids {
            if let Err(e) = self.call_handler(&id, payload.clone(), self.limits.timeout) {
                errs.push(format!("event '{name}': {e}"));
            }
        }
        errs
    }
}

pub fn event_matches(pattern: &str, name: &str) -> bool {
    pattern == "*" || pattern == name || pattern.strip_suffix(".*").map(|p| name.starts_with(p) && name[p.len()..].starts_with('.')).unwrap_or(false)
}

const MAKE_CTX: &str = r#"
local req = ...
local function resp(kind, status, body, extra)
  local r = { __fuse_response = true, kind = kind, status = status, body = body }
  if extra then for k, v in pairs(extra) do r[k] = v end end
  return r
end
function req.json(v, status) return resp("json", status or 200, v) end
function req.text(s, status) return resp("text", status or 200, tostring(s)) end
function req.html(s, status) return resp("html", status or 200, tostring(s)) end
function req.status(code) return resp("empty", code or 204) end
function req.redirect(url, status) return resp("empty", status or 302, nil, { headers = { location = url } }) end
function req.error(status, message) return resp("json", status or 400, { error = { code = "plugin_error", message = tostring(message or "error") } }) end
return req
"#;

/// Remove dangerous globals and install controlled replacements.
fn sandbox(lua: &Lua) -> mlua::Result<()> {
    let g = lua.globals();
    for name in [
        "dofile", "loadfile", "load", "loadstring", "require", "collectgarbage", "os", "io", "debug", "package", "print", "module",
        "newproxy",
    ] {
        g.set(name, mlua::Value::Nil)?;
    }
    if let Ok(string) = g.get::<Table>("string") {
        string.set("dump", mlua::Value::Nil)?;
    }
    let f = lua.load(MAKE_CTX).set_name("=make_ctx").into_function()?;
    lua.set_named_registry_value("fuse_make_ctx", f)?;
    g.set("plugin", lua.create_table()?)?;
    Ok(())
}
