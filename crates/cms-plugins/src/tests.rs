//! DB-less tests: sandbox restrictions, resource limits and `cms` API registration.
use crate::manifest::Manifest;
use crate::runtime::{Limits, PluginRuntime};
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;

fn manifest(perms: &[&str]) -> Manifest {
    serde_json::from_value(json!({"id":"demo","name":"Demo","version":"1.0.0","permissions":perms})).unwrap()
}

fn rt_with(perms: &[&str], limits: Limits) -> Arc<PluginRuntime> {
    PluginRuntime::new(manifest(perms), std::env::temp_dir(), None, limits).unwrap()
}

fn rt(perms: &[&str]) -> Arc<PluginRuntime> {
    rt_with(perms, Limits::default())
}

#[test]
fn dangerous_libs_unavailable() {
    let r = rt(&[]);
    for g in ["os", "io", "debug", "package", "dofile", "loadfile", "load", "loadstring", "collectgarbage"] {
        assert_eq!(r.eval_json(&format!("return {g} == nil")).unwrap(), json!(true), "{g} must be nil");
    }
    assert!(r.eval_json("return os.execute('true')").is_err());
    assert!(r.eval_json("return io.open('/etc/passwd')").is_err());
    assert!(r.eval_json("return string.dump(function() end)").is_err());
    // safe things still work
    assert_eq!(r.eval_json("return string.upper('a') .. math.floor(2.5) .. #table.concat({1,2})").unwrap(), json!("A22"));
}

#[test]
fn require_confined_to_plugin_dir() {
    let r = rt(&[]);
    assert!(r.eval_json("return require('../../etc/passwd')").is_err());
    assert!(r.eval_json("return require('/etc/passwd')").is_err());
}

#[test]
fn infinite_loop_aborted() {
    let limits = Limits { max_instructions: 5_000_000, timeout: Duration::from_secs(5), ..Limits::default() };
    let r = rt_with(&[], limits);
    let start = std::time::Instant::now();
    let e = r.eval_json("while true do end").unwrap_err().to_string();
    assert!(e.contains("limit") || e.contains("timeout"), "{e}");
    assert!(start.elapsed() < Duration::from_secs(10));
    // runtime remains usable afterwards
    assert_eq!(r.eval_json("return 1 + 1").unwrap(), json!(2));
}

#[test]
fn timeout_aborts() {
    let limits = Limits { max_instructions: i64::MAX / 2, timeout: Duration::from_millis(200), ..Limits::default() };
    let r = rt_with(&[], limits);
    let e = r.eval_json("local i = 0 while true do i = i + 1 end").unwrap_err().to_string();
    assert!(e.contains("timeout"), "{e}");
}

#[test]
fn memory_limit_enforced() {
    let limits = Limits { memory_bytes: 16 * 1024 * 1024, ..Limits::default() };
    let r = rt_with(&[], limits);
    let e = r.eval_json("local t = {} for i = 1, 1e9 do t[i] = string.rep('x', 1024) .. i end return #t").unwrap_err().to_string();
    assert!(e.to_lowercase().contains("memory"), "{e}");
    assert_eq!(r.eval_json("return 'ok'").unwrap(), json!("ok"));
}

#[test]
fn deep_recursion_is_error_not_crash() {
    let r = rt(&[]);
    assert!(r.eval_json("local function f(n) return 1 + f(n + 1) end return f(1)").is_err());
}

#[test]
fn route_registration_and_capabilities() {
    let r = rt(&["routes.register"]);
    r.exec_source(
        r#"
        cms.routes.get("/api/products", function(ctx) return ctx.json({ok=true}) end)
        cms.routes.register({ method = "POST", path = "/products/:id", permission = "products.write", handler = function(ctx) return ctx.json(ctx.params) end })
        "#,
        "t",
    )
    .unwrap();
    let reg = r.registry();
    assert_eq!(reg.routes.len(), 2);
    assert_eq!(reg.routes[0].path, "/products"); // /api prefix stripped
    assert_eq!(reg.routes[1].permission.as_deref(), Some("products.write"));
    // duplicate rejected
    assert!(r.exec_source(r#"cms.routes.get("/products", function() end)"#, "t").is_err());
    // calling a handler works and ctx helpers produce response markers
    let id = reg.routes[0].handler_id.clone();
    let out = r.call_route(&id, json!({"method":"GET","path":"/products","params":{}})).unwrap();
    assert_eq!(out["__fuse_response"], json!(true));
    assert_eq!(out["body"], json!({"ok": true}));
    // registration after load is refused
    assert!(r.eval_json(r#"cms.routes.get("/late", function() end)"#).is_err());
}

#[test]
fn missing_capability_denied() {
    let r = rt(&[]);
    for src in [
        r#"cms.routes.get("/x", function() end)"#,
        r#"cms.events.on("a.b", function() end)"#,
        r#"cms.jobs.register({id="j", schedule="* * * * *", handler=function() end})"#,
        r#"cms.admin.register_page({id="p"})"#,
        r#"cms.admin.register_navigation({label="p"})"#,
        r#"cms.admin.register_widget({id="p"})"#,
        r#"cms.ui.register_component({name="p"})"#,
        r#"cms.content_types.register({name="p"})"#,
        r#"cms.entities.register({name="p", fields={a={type="string"}}})"#,
    ] {
        let e = r.exec_source(src, "t").unwrap_err().to_string();
        assert!(e.contains("permission denied"), "{src}: {e}");
    }
    assert!(r.eval_json(r#"return cms.http.get("http://example.com")"#).unwrap_err().to_string().contains("http.outbound"));
}

#[test]
fn full_registration_surface() {
    let r = rt(&["routes.register", "database.read", "database.write", "events.subscribe", "jobs.register", "admin.register", "content.register"]);
    r.exec_source(
        r#"
        cms.entities.register({ name = "product", fields = {
            id = { type = "uuid", primary = true },
            title = { type = "string", required = true },
            price = { type = "decimal", required = true },
            active = { type = "boolean", default = true } } })
        cms.events.on("order.created", function(o) cms.log.info("order", o.id) end)
        cms.jobs.register({ id = "expire-pending-orders", schedule = "*/10 * * * *", handler = function() end })
        cms.permissions.register("products.read", "Read products")
        cms.roles.grant("editor", { "products.read" })
        cms.settings.register({ key = "ecommerce.currency", label = "Currency", type = "select", default = "USD", options = {"USD","EUR"} })
        cms.admin.register_page({ id = "products", title = "Products", path = "/products", icon = "package", component = "demo:Products", permission = "products.read" })
        cms.admin.register_navigation({ label = "Products", icon = "package", href = "/products", group = "Commerce" })
        cms.admin.register_widget({ id = "sales", title = "Sales", component = "demo:Sales" })
        cms.ui.register_component({ name = "ProductCard", slot = "storefront" })
        cms.content_types.register({ name = "review", label = "Review", fields = {} })
        "#,
        "t",
    )
    .unwrap();
    let reg = r.registry();
    assert_eq!(reg.entities[0].table, "plugin_demo_product");
    assert_eq!(reg.events.len(), 1);
    assert_eq!(reg.jobs[0].id, "expire-pending-orders");
    assert_eq!(reg.permissions[0].0, "products.read");
    assert_eq!(reg.grants[0].0, "editor");
    assert_eq!(reg.pages[0]["component"], json!("demo:Products"));
    assert_eq!(reg.pages[0]["plugin"], json!("demo"));
    assert_eq!(reg.nav[0]["group"], json!("Commerce"));
    assert_eq!(reg.widgets.len(), 1);
    assert_eq!(reg.components.len(), 1);
    assert_eq!(reg.content_types.len(), 1);
    // settings default and set work without a DB (in-memory)
    assert_eq!(r.eval_json(r#"return cms.settings.get("ecommerce.currency")"#).unwrap(), json!("USD"));
    r.eval_json(r#"cms.settings.set("ecommerce.currency", "EUR")"#).unwrap();
    assert_eq!(r.eval_json(r#"return cms.settings.get("ecommerce.currency")"#).unwrap(), json!("EUR"));
    assert!(r.eval_json(r#"cms.settings.set("unknown", 1)"#).is_err());
    // db accessors exist for registered entities only; without a host they fail cleanly
    assert!(r.eval_json(r#"return cms.db.product.find_many({})"#).unwrap_err().to_string().contains("not available"));
    assert!(r.eval_json(r#"return cms.db.nope"#).is_err());
    // invalid input is rejected before touching the database
    assert!(r.eval_json(r#"return cms.db.product.create({title = "x"})"#).unwrap_err().to_string().contains("required"));
    // event dispatch runs handlers and isolates errors
    assert!(r.dispatch_event("order.created", &json!({"id": 1})).is_empty());
}

#[test]
fn event_handler_errors_are_isolated() {
    let r = rt(&["events.subscribe"]);
    r.exec_source(r#"cms.events.on("x.*", function() error("boom") end)"#, "t").unwrap();
    let errs = r.dispatch_event("x.y", &json!({}));
    assert_eq!(errs.len(), 1);
    assert!(errs[0].contains("boom"));
    assert!(r.dispatch_event("other.y", &json!({})).is_empty());
}

#[test]
fn roles_grant_limited_to_own_permissions() {
    let r = rt(&[]);
    assert!(r.exec_source(r#"cms.roles.grant("editor", {"users.write"})"#, "t").is_err());
    let r = rt(&["roles.grant"]);
    r.exec_source(r#"cms.roles.grant("editor", {"users.write"})"#, "t").unwrap();
}

#[test]
fn emit_namespacing() {
    use crate::api::emit_allowed;
    assert!(emit_allowed("shop", "order.created"));
    assert!(emit_allowed("shop", "shop.anything"));
    assert!(!emit_allowed("shop", "user.login"));
    assert!(!emit_allowed("shop", "content.published"));
    assert!(!emit_allowed("shop", "nodot"));
}

#[test]
fn lifecycle_hooks() {
    let r = rt(&[]);
    r.exec_source(
        r#"
        local state = {}
        function plugin.install() state.installed = true end
        function plugin.upgrade(prev) state.prev = prev end
        function plugin.activate() state.active = true end
        function plugin.dump() return state end
        "#,
        "t",
    )
    .unwrap();
    assert!(r.call_lifecycle("install", vec![]).unwrap());
    assert!(r.call_lifecycle("upgrade", vec![json!("0.9.0")]).unwrap());
    assert!(!r.call_lifecycle("uninstall", vec![]).unwrap());
    assert_eq!(r.eval_json("return plugin.dump()").unwrap(), json!({"installed": true, "prev": "0.9.0"}));
}

#[test]
fn json_roundtrip_arrays_and_empty() {
    let r = rt(&[]);
    assert_eq!(r.eval_json("return cms.json.array({})").unwrap(), json!([]));
    assert_eq!(r.eval_json("return {1,2,3}").unwrap(), json!([1, 2, 3]));
    assert_eq!(r.eval_json("return {a=1,b={x=true}}").unwrap(), json!({"a":1,"b":{"x":true}}));
    assert_eq!(r.eval_json(r#"return cms.json.decode('{"a":[1,2]}').a[2]"#).unwrap(), json!(2));
}
