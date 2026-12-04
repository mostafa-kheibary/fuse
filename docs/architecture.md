# Architecture

```
            +------------------ cms-server (axum) ------------------+
 browser -> | /api/v1/*  core REST      cms-core                    |
            | /api/p/<plugin>/*         cms-plugins (Lua routes)    |
            | /admin                    Svelte SPA (admin/dist)     |
            | /*  public site (SSR)     cms-themes (V8 + Svelte)    |
            +--------------------------+----------------------------+
                                       | sqlx
                                   PostgreSQL
```

## Crates
- **cms-core**: `Config`, `AppState {pool, config, events}`, migrations, sessions (`fuse_session` cookie), roles and
  permissions, content/blog/media, `EventBus`, jobs table, audit log.
- **cms-plugins**: one sandboxed Lua 5.4 state (mlua) per plugin. The `cms` API checks the manifest capabilities
  on every call. Entities generate namespaced tables (`plugin_<id>_*`) with parameterized CRUD. Handlers run with
  instruction/time/memory limits off the async threads. Plugins register routes, admin pages, jobs and event handlers
  into a registry that the server exposes at `/api/v1/admin/registry` and `/api/v1/plugins`.
- **cms-themes**: theme registry, field extraction (`fields.json`), SSR of compiled Svelte modules in isolated contexts,
  theme editor storage.
- **cms-server**: composes the routers; `cms-cli` (`cms`) is the developer tool and talks to the server over HTTP.

## Request flow (plugin route)
request -> session/permission middleware -> route owner lookup (plugin id + path) -> Lua handler in sandbox ->
entity API -> parameterized SQL -> JSON response. Events emitted by handlers go through the core bus to all subscribers.

## Lifecycle
install (copy + migrate) -> activate (register permissions, routes, jobs; grant approved capabilities) ->
deactivate (unregister, keep data) -> uninstall (explicit retention policy).

## Security model
Capabilities declared in `plugin.json` are enforced at runtime; plugins cannot reach internal services, raw SQL
outside their namespace, the filesystem or private network addresses. Admin pages and API routes check user permissions.
Plugin Svelte components only get a scoped HTTP client.
