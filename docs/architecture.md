# Architecture

```
            +------------------ cms-server (axum) ------------------+
 browser -> | /api/v1/*  core REST      cms-core                    |
            | /api/p/<plugin>/*         cms-plugins (Lua routes)    |
            | /admin                    Svelte SPA (apps/admin)     |
            | /*  public site (SSR)     cms-themes (Node + Svelte)  |
            +--------------------------+----------------------------+
                                       | sqlx
                          SQLite or PostgreSQL (DATABASE_URL)
```

## Repository
Rust is a Cargo workspace under `crates/`; JavaScript is an npm workspace under `apps/` (deployed, not
published) and `packages/` (published to npm). The [README](../README.md#repository-layout) has the full map.

## Crates
- **cms-core**: database layer (`db.rs`: one portable SQL dialect for every supported database), `Config`, `AppState {pool, config, events}`, migrations, sessions (`fuse_session` cookie), roles and
  permissions, content/blog/media, `EventBus`, jobs table, audit log.
- **cms-plugins**: one sandboxed Lua 5.4 state (mlua) per plugin. The `cms` API checks the manifest capabilities
  on every call. Entities generate namespaced tables (`plugin_<id>_*`) with parameterized CRUD. Handlers run with
  instruction/time/memory limits off the async threads. Plugins register routes, admin pages, jobs and event handlers
  into a registry that the server exposes at `/api/v1/admin/registry` and `/api/v1/plugins`.
- **cms-themes**: theme registry, theme editor storage, and SSR. Rendering is delegated to a long-lived Node process
  (`packages/theme-tooling/ssr-worker.mjs`); themes are compiled ahead of time by `packages/theme-tooling/build.mjs`.
- **cms-server**: composes the routers; `cms-cli` (`cms`) is the developer tool and talks to the server over HTTP.

## Request flow (plugin route)
request -> session/permission middleware -> route owner lookup (plugin id + path) -> Lua handler in sandbox ->
entity API -> parameterized SQL -> JSON response. Events emitted by handlers go through the core bus to all subscribers.

## Lifecycle
install (upload, validate, extract into DATA_DIR/plugins) -> activate (migrate; register permissions, routes, jobs; grant approved capabilities) ->
deactivate (unregister, keep data) -> uninstall (explicit retention policy).

## Security model
Capabilities declared in `plugin.json` are enforced at runtime; plugins cannot reach internal services, raw SQL
outside their namespace, the filesystem or private network addresses. Admin pages and API routes check user permissions.
Plugin Svelte components only get a scoped HTTP client.
