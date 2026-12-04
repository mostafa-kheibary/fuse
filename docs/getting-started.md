# Getting started

## Requirements
Rust (stable) and Node 20+ (themes, Svelte components). No database server is needed: the default is SQLite.

## Run from source
```bash
export ADMIN_EMAIL=admin@example.com ADMIN_PASSWORD=change-me-now   # first administrator
cargo run -p cms-server            # creates data/fuse.db (SQLite), migrates it and serves on :3000
```
## Database
`DATABASE_URL` alone picks the database. Unset means SQLite at `DATA_DIR/fuse.db`.

| Database | `DATABASE_URL` |
|---|---|
| SQLite (default) | `sqlite://data/fuse.db` |
| PostgreSQL | `postgres://user:password@host:5432/fuse` |

The schema and every query are the same on both, so nothing else changes when you switch. Data is not copied
between databases: a new `DATABASE_URL` starts with an empty database. MySQL is not supported.

Configuration is environment based: `DATABASE_URL`, `BIND_ADDR` (0.0.0.0:3000), `DATA_DIR` (./data),
`ADMIN_DIR` (./admin/dist). `cms` also reads a `.env` file;
in this repository copy `.env.example`, which points `ADMIN_DIR` at `apps/admin/dist`.

## Installing plugins and themes
Plugins and themes are installed by uploading an archive: in the admin (Plugins → Upload plugin,
Themes → Upload theme) or with `cms plugin install` / `cms theme install`. Accepted formats are `.zip` and
`.tar.gz` (`.tgz`), with the files at the root of the archive or inside one top-level folder; RAR is not
supported. The server validates the upload and stores it in `DATA_DIR/plugins/<id>` or `DATA_DIR/themes/<id>`.
Uploading an id that is already installed upgrades it and keeps its data and settings. A theme without
`dist/build.json` is built by the server after the upload.

## The CLI
| Command | Purpose |
|---|---|
| `cms init [dir]` | create `plugins/ themes/ data/ types/`, `.env`, `.luarc.json` |
| `cms dev` | run the server, upload `./plugins` and `./themes` to it, and upload each again when it changes |
| `cms build` | validate plugins, build Svelte components, themes, admin UI, release server |
| `cms start` | run the production server |
| `cms db migrate` | run core and plugin migrations (`cms-server migrate`) |
| `cms plugin create <id> [-t template]` | scaffold; templates: `basic entity admin-dashboard api content-type worker fullstack-svelte` |
| `cms plugin validate <id\|path>` | offline: manifest schema, Lua 5.4 syntax, permission names, migrations, sandbox use |
| `cms plugin test <id\|path>` | offline: runs `tests/*.lua` against a mock `cms` |
| `cms plugin pack <id>` | produce `<id>-<version>.zip` |
| `cms plugin install <dir\|archive> [--activate]` | validate a directory and upload it to the server (archives are uploaded as is) |
| `cms plugin activate\|deactivate <id>` | call the server API |
| `cms theme create\|build\|activate <id>` | scaffold, compile via `@fuse-cms/theme-tooling`, activate |
| `cms theme install <dir\|archive> [--activate]` | upload a theme to the server, which builds it |

Commands that talk to a running server use `CMS_URL` (default `http://127.0.0.1:3000`) and authenticate with
`CMS_EMAIL` + `CMS_PASSWORD` (an admin user) or a session token in `CMS_TOKEN`.

## Your first plugin
```bash
cms plugin create notes --template entity
cms plugin validate notes
cms plugin test notes
cms plugin install plugins/notes # upload to the running server
cms plugin activate notes        # approve requested permissions in the admin
curl localhost:3000/api/p/notes/items
```

## Editor setup
`.luarc.json` + `types/*.lua` give VS Code (Lua language server) autocomplete for the `cms` API.

## Plugin tests
Files in `tests/*.lua` run with globals `test(name, fn)`, `assert_eq(a, b)`, `registry` (everything the plugin
registered), `call_route(method, path, {body=, query=, params=, user=})` and an in-memory `cms.db`.
The mock covers registration logic, not SQL semantics.
