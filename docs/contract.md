# Fuse build contract (shared by all workstreams; [spec.md](spec.md) is the full spec)

> Written while the first version was built. Paths have since moved: `admin/` is `apps/admin/`, and the theme
> tooling is `packages/theme-tooling/`. The database layer is now portable (`cms_core::Pool` from
> `crates/cms-core/src/db.rs`, SQLite or PostgreSQL), so read `PgPool` below as `cms_core::Pool`.

Workspace crates (each owned by ONE workstream, do not edit others' dirs):
- crates/cms-core    (lib)  [A] config, AppState, db+migrations, auth/sessions/roles/permissions, content (+blog, categories, tags, revisions, search), media, events bus, jobs table, audit, REST `/api/v1/*`. 
- crates/cms-plugins (lib)  [B] mlua Lua 5.4 sandbox, `cms` API, plugin manager, entities, plugin routes, jobs, settings, admin registry. Depends on cms-core.
- crates/cms-themes  (lib)  [C] theme registry, field extraction, SSR, theme editor storage/API. Depends on cms-core.
- crates/cms-server  (bin)  [A] composes core + plugins + themes routers. 
- crates/cms-cli     (bin `cms`) [E] CLI.
Non-Rust: admin/ (Svelte 5 + Vite + Tailwind, builds to admin/dist) [D]; themes/ & plugins/ examples [C]/[E]; docs/, types/, docker [E].

cms-core public API that others rely on (A must provide these exact names, early):
- `cms_core::Config` (from env: DATABASE_URL, BIND_ADDR default 0.0.0.0:3000, DATA_DIR default ./data, ADMIN_DIR ./admin/dist). Installed plugins and themes live in `DATA_DIR/plugins` and `DATA_DIR/themes` (`Config::plugins_dir()` / `themes_dir()`), filled only by uploads to `POST /api/v1/plugins/install` and `POST /api/v1/themes/install` (.zip or .tar.gz)
- `cms_core::AppState { pub pool: sqlx::PgPool, pub config: Arc<Config>, pub events: EventBus }` (Clone)
- `cms_core::events::EventBus` : `emit(&self, name:&str, payload: serde_json::Value)`, `subscribe(&self) -> tokio::sync::broadcast::Receiver<Event{name,payload}>`
- `cms_core::auth::CurrentUser` axum extractor (`FromRequestParts<AppState>`), fields `id: Uuid, email, roles: Vec<String>, permissions: HashSet<String>`; `fn can(&self, perm:&str)->bool`; `OptionalUser` variant. Cookie session `fuse_session`.
- `cms_core::permissions::register(&PgPool, name, description)`, `roles::grant(&PgPool, role, &[perms])`
- `cms_core::content::{query(...)}` JSON-returning functions used by themes: list(type, filters, limit, offset), get_by_slug(type, slug).
- `cms_core::run_migrations(&PgPool)`; `cms_core::router(AppState) -> axum::Router` (api under /api/v1, media under /media, health /healthz)
- Core migrations in crates/cms-core/migrations. Plugins add own migrations tracked in `plugin_migrations`; plugin tables are `plugin_<id>_<name>`.
Other crates expose: `cms_plugins::PluginManager::new(AppState).await`, `.router() -> Router`, `.start()`; `cms_themes::ThemeManager::new(AppState)`, `.router() -> Router` (fallback public routes `/*`, `/api/v1/themes/*`, `/api/v1/theme-editor/*`, `/themes-assets/*`).
cms-server mounts: core router, `/api/v1/plugins*` & plugin routes (/api/p/<plugin_id>/...), themes router as fallback, admin SPA at /admin.
HTTP admin API for admin UI: /api/v1/auth/{login,logout,me,register}, /api/v1/users, /roles, /permissions, /content-types, /content, /categories, /tags, /media, /settings, /plugins (list/activate/deactivate), /themes (list/activate), /theme-editor/*, /audit-logs, /admin/registry (plugin-registered nav/pages/widgets).
No Postgres may be available locally: code must `cargo check` and unit-test without a DB; use `cargo check`/`cargo test` for verification, and don't block on a running DB. Keep it compiling. Be fast and pragmatic: working vertical slices over completeness.

Toolchain pins: axum 0.7, sqlx 0.8, tokio 1, tower-http 0.6; shared versions in root Cargo.toml [workspace.dependencies]. `cms_core::Error`/`ApiResult<T>` implement IntoResponse.

## Core REST notes (A)
- Lists return plain JSON arrays, except `GET /api/v1/content` and `/search` which return `{items,total,limit,offset}` (query: type,status,category,tag,q,order,limit,offset). Errors: `{"error":{"code","message"}}`.
- Auth: cookie `fuse_session` or `Authorization: Bearer <token>` (login/register responses include `token`). First registered user becomes `administrator`; later registration requires setting `auth.allow_registration=true`.
- `permissions::register` also grants the permission to role `administrator`. `content::list` returns a JSON array (`Value`); `Filters.status=None` means published only.
- cms-server: `cms-server migrate` runs migrations and exits. Features: `themes` (default), `plugins` (enable once cms-plugins compiles; Dockerfile tries both). Jobs worker: `cms_core::jobs::JobRunner` (register handlers by kind).
