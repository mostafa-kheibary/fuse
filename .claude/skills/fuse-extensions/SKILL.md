---
name: fuse-extensions
description: How to write plugins (Lua + Svelte admin UI) and themes (Svelte SSR) for the Fuse CMS in this repo. Use when creating, changing, validating or debugging anything under plugins/ or themes/, or when asked how Fuse extensions work.
---

# Writing Fuse plugins and themes

Fuse core is app-agnostic. Application features are **plugins** (backend in Lua 5.4, admin UI in Svelte);
the public site is a **theme** (Svelte 5, compiled ahead of time, SSR'd by a Node worker).
Never add app-specific features to `crates/`. This repo is the core only: it ships no plugins or themes; scaffold new ones with `cms plugin create` / `cms theme create`.

Source of truth, read these before guessing an API:
- `types/*.lua` – LuaLS signatures for the whole `cms` API (`cms.routes.lua`, `cms.db.lua`, ...)
- `docs/plugin-api.md`, `docs/themes.md`, `docs/contract.md`
- `crates/cms-plugins/src/api.rs` (real Lua API), `crates/cms-themes/src/` (theme engine), `packages/theme/index.js` (`@fuse-cms/theme`)

## Plugins

Layout: `plugins/<id>/{plugin.json, main.lua, migrations/NNN_name.sql, assets/admin/<Name>.js, src/admin/<Name>.svelte, tests/*.lua, README.md}`

`plugin.json`: `id` (`^[a-z][a-z0-9_]{0,31}$`), `name`, `version` (semver), `main`, `runtime: {"lua":"5.4"}`,
`permissions` (capabilities). Capabilities are enforced at call time; a `cms.*` call without its capability errors:
`database.read database.write routes.register content.register admin.register events.subscribe events.emit jobs.register media.read http.outbound roles.grant`.

Rules that bite:
- Tables must be named `plugin_<id>_<name>` (migrations and entities); `id`, `created_at`, `updated_at` are automatic for entities.
- The database is SQLite by default or PostgreSQL (`DATABASE_URL`). Migration SQL must be portable: TEXT for ids, timestamps and JSON, BIGINT for integers and booleans (0/1), no `now()`/`gen_random_uuid()`/`jsonb`; the plugin supplies ids and timestamps. Rules and helpers: `crates/cms-core/src/db.rs`.
- Routes mount at `/api/p/<id>/...` (a leading `/api` in the path is stripped). **Routes are public unless you pass `permission` or `auth`.**
  Signature: `cms.routes.post(path, handler, { permission = "x.manage" })` (options may also come before the handler). Always protect writes and admin reads.
- Never trust client prices/ids: re-read from the DB in handlers. Money as integer cents.
- Handler `ctx`: `params query body headers user`; return `ctx.json(data, status)`, `ctx.error(status, msg)`, `ctx.redirect(url)`. `ctx.user` is nil for anonymous requests; `ctx.user.permissions` is a set table (`ctx.user.permissions["x"]`). `ctx.error` returns `{error={code="plugin_error",message=...}}`.
- Sandbox: no `os`, `io`, `debug`, `package`, `load*`. No wall clock (use SQL `now()` via migrations/entities or cron jobs). Instruction/time/memory limits apply.
- DB: `cms.db.<entity>.create/find_by_id/find_one/find_many/count/update/delete`; `where` supports `{gt,lt,gte,lte,ne,like,ilike,is_null}`. Use SQL migrations for anything non-trivial. Entity registration only does `CREATE TABLE IF NOT EXISTS` (never alters).
- Register permissions (`cms.permissions.register`) and grant (`cms.roles.grant("administrator", {...})`); the administrator role gets registered permissions automatically.
- Custom event names must be dotted and not use reserved prefixes (`user.`, `content.`, `media.`, ...). Cron jobs use 5-field UTC cron.
- Lifecycle hooks on the global `plugin` table: `install activate deactivate upgrade(prev) uninstall`. Make seeding idempotent. Deactivation keeps data.

Admin UI: register with `cms.admin.register_navigation{label,href,icon,group,permission}`, `register_page{id,title,path,component="<id>:<Name>",permission}`, `register_widget{...}`, `cms.ui.register_component{id,source}`.
The admin loads `/plugin-assets/<id>/admin/<Name>.js` (served from the installed copy's `assets/`, in `DATA_DIR/plugins/<id>/`). The module must `export default function mount(el, { api, notify, user, can }) { ...; return { destroy() {} } }`.
`api.get/post/put/delete(path, body)` call `/api/p/<id>/<path>` with the user's session. Ship a pre-built plain ES module; Svelte sources in `src/admin/` are optional.

Workflow:
```bash
cargo build -p cms-cli                         # produces ./target/debug/cms
./target/debug/cms plugin create <id> --template <basic|entity|api|admin-dashboard|content-type|worker|fullstack-svelte>
./target/debug/cms plugin validate <id>        # manifest, Lua syntax, permissions, table names
./target/debug/cms plugin test <id>            # runs tests/*.lua against a mock cms
./target/debug/cms plugin install plugins/<id>  # upload to the running server (CMS_URL, CMS_EMAIL, CMS_PASSWORD)
```
The server only runs what was uploaded to it (a .zip or .tar.gz, not RAR; stored in `DATA_DIR/plugins/<id>`): upload with `cms plugin install`, the admin (Plugins → Upload plugin) or `POST /api/v1/plugins/install` (multipart field `file`). Uploading the same id again upgrades it. `cms dev` uploads `./plugins` and `./themes` and re-uploads on change.
Activate via admin UI or `POST /api/v1/plugins/<id>/activate` (needs `plugins.manage`).
Plugin unit tests use the mock in `crates/cms-cli/src/mock_cms.lua`; real behaviour needs a running stack, so also hit the routes with curl.

## Themes

Layout: `themes/<id>/{theme.json, src/layouts/MainLayout.svelte, src/pages/<Page>.svelte, src/components/, src/styles/app.css, assets/}`.
Build: `node packages/theme-tooling/build.mjs themes/<id>` (run `npm install` at the repo root once) → `dist/server`, `dist/client`, `dist/assets`, `dist/fields.json`.
Install with `cms theme install themes/<id>` (or Themes → Upload theme, or `POST /api/v1/themes/install`); the server builds an uploaded theme that has no `dist/build.json` and stores it in `DATA_DIR/themes/<id>`.
**A theme must be built before activation**; activate with the admin UI, `cms theme activate <id>` or `POST /api/v1/themes/<id>/activate`.

`theme.json`: `id, name, version, stylesheets[], notFound, routes:[{ "pattern": "/product/:slug", "page": "Product", "static": false, "preload": [...] }]`.
Most specific route wins. `preload` entries (`{op, type, slug, opts}`) seed data so SSR needs no extra pass.

Data (`import { cms } from "@fuse-cms/theme"`), all synchronous inside components (Svelte SSR is sync):
- `cms.content.list(type, {limit, offset, category, tag, sort})`, `.get(type, slug)`, `.search(text)`, `.categories()`, `.tags()`
- `cms.data("plugin:<id>/<route>", params)` → anonymous GET `/api/p/<id>/<route>?params` (public plugin routes only; returns `null` on failure, so always guard)
- `cms.site()`, `cms.request()`, `cms.user()`, `cms.response.status(404)`, `cms.response.redirect(url, code)`
- Misses are collected and the page re-renders (up to 5 passes), so don't put side effects in components.
- Route params arrive as the `params` prop.

Editable fields (visual theme editor): `const hero = cms.field("home.hero.title", { label, type, default })` then use `hero.value`.
Keys are dotted and grouped by prefix; types: text textarea richtext number boolean color image video file url email select multiselect date repeater object. Repeaters take `fields: { title: {type, label}, ... }`.
Fields are extracted by **static analysis** of `cms.field(...)` calls: use string-literal keys and plain object-literal options (no computed keys, no spreading).

SSR safety: no `window`/`document`/`localStorage` at module scope or during render; touch them in `onMount`/event handlers. Client code (cart, checkout) calls `/api/p/<plugin>/...` with `fetch`.
Put `<svelte:head>` SEO tags (title, description, JSON-LD) in pages. Plain CSS in `src/styles/` is fine; no Tailwind build is required.

Editing flow: `GET /api/v1/theme-editor/fields`, `PUT /draft {values}`, `POST /publish`, preview with `?preview=draft` (logged-in admin).

## Running and verifying

```bash
docker compose up -d --build      # image builds the admin and the server; ./data holds the database and installed plugins/themes
```
- Plugins and themes are not part of the image: upload them to the running container (`CMS_URL=http://localhost:3000 cms plugin install ...`).
- Auth for scripted checks: `POST /api/v1/auth/login {email,password}` → `token`, then `Authorization: Bearer <token>`. The first registered user becomes administrator.
- Verify end to end: activate plugin, activate theme, load pages with curl, exercise plugin routes anonymously AND authenticated (anonymous writes must be 401).
- `cargo test --workspace` must keep passing.
