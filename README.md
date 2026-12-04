# Fuse CMS

A self-hosted, extensible CMS: a Rust core, **Lua plugins** for behaviour, and **Svelte** for admin UI and themes.

- **Core** (Rust, Axum, PostgreSQL): auth, roles/permissions, content, blog, media, events, jobs, audit logs, REST API.
- **Plugins** (Lua 5.4, sandboxed): entities, routes, admin pages, settings, events, scheduled jobs. Optional Svelte components.
- **Themes** (Svelte, SSR): complete public frontends with a visual editor driven by `cms.field(...)`.
- **CLI** (`cms`): scaffolding, validation, testing, packaging, dev server.

## Quick start

```bash
cargo build --release                 # builds cms-server and cms
export DATABASE_URL=postgres://cms:password@localhost:5432/cms
./target/release/cms init my-site && cd my-site
cms db migrate
cms plugin create hello --template api
cms plugin validate hello && cms plugin test hello
cms dev
```

Admin UI: `http://localhost:3000/admin`. Health: `/healthz`.

## Repository layout

| Path | Contents |
|---|---|
| `crates/cms-core` | config, DB, auth, content, media, events, REST API |
| `crates/cms-plugins` | Lua runtime and plugin manager |
| `crates/cms-themes` | theme registry, SSR, theme editor |
| `crates/cms-server` | server binary composing everything |
| `crates/cms-cli` | the `cms` CLI |
| `admin/` | Svelte admin SPA |
| `themes/`, `themes-tooling/` | themes and their build tooling |
| `plugins/` | `shop` (reference e-commerce plugin) |
| `types/`, `.luarc.json` | Lua language-server definitions for the `cms` API |
| `docs/` | documentation |

## Docs

[Getting started](docs/getting-started.md) / [Plugin API](docs/plugin-api.md) / [Themes](docs/themes.md) /
[Deployment](docs/deployment.md) / [Architecture](docs/architecture.md). Full specification: [idea.md](idea.md).

## Editor support

Open the repo (or a project created by `cms init`) in VS Code with the Lua language server; `.luarc.json`
points it at `types/` for autocomplete and diagnostics on `cms.*`.
