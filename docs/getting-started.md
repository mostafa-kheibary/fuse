# Getting started

## Requirements
Rust (stable), PostgreSQL 15+, Node 20+ (themes, Svelte components).

## Run from source
```bash
export DATABASE_URL=postgres://cms:password@localhost:5432/cms
cargo run -p cms-server            # migrates the DB and serves on :3000
```
Configuration is environment based: `DATABASE_URL`, `BIND_ADDR` (0.0.0.0:3000), `DATA_DIR` (./data),
`PLUGINS_DIR` (./plugins), `THEMES_DIR` (./themes), `ADMIN_DIR` (./admin/dist). `cms` also reads a `.env` file.

## The CLI
| Command | Purpose |
|---|---|
| `cms init [dir]` | create `plugins/ themes/ data/ types/`, `.env`, `.luarc.json` |
| `cms dev` | run the server, watch plugins/themes, re-validate on change, ask server to reload |
| `cms build` | validate plugins, build Svelte components, themes, admin UI, release server |
| `cms start` | run the production server |
| `cms db migrate` | run core and plugin migrations (`cms-server migrate`) |
| `cms plugin create <id> [-t template]` | scaffold; templates: `basic entity admin-dashboard api content-type worker fullstack-svelte` |
| `cms plugin validate <id\|path>` | offline: manifest schema, Lua 5.4 syntax, permission names, migrations, sandbox use |
| `cms plugin test <id\|path>` | offline: runs `tests/*.lua` against a mock `cms` |
| `cms plugin pack <id>` | produce `<id>-<version>.zip` |
| `cms plugin install <dir\|zip> [--activate]` | validate and copy into `PLUGINS_DIR` |
| `cms plugin activate\|deactivate <id>` | call the server API |
| `cms theme create\|build\|activate <id>` | scaffold, compile via `themes-tooling/build.mjs`, activate |

Commands that talk to a running server use `CMS_URL` (default `http://127.0.0.1:3000`) and authenticate with
`CMS_EMAIL` + `CMS_PASSWORD` (an admin user) or a session token in `CMS_TOKEN`.

## Your first plugin
```bash
cms plugin create notes --template entity
cms plugin validate notes
cms plugin test notes
cms plugin activate notes        # server reads PLUGINS_DIR; approve requested permissions in the admin
curl localhost:3000/api/p/notes/items
```
Try the reference plugin: `cms plugin validate shop && cms plugin test shop`.

## Editor setup
`.luarc.json` + `types/*.lua` give VS Code (Lua language server) autocomplete for the `cms` API.

## Plugin tests
Files in `tests/*.lua` run with globals `test(name, fn)`, `assert_eq(a, b)`, `registry` (everything the plugin
registered), `call_route(method, path, {body=, query=, params=, user=})` and an in-memory `cms.db`.
The mock covers registration logic, not SQL semantics.
