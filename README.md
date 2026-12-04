# Fuse

A self-hosted CMS with a small Rust core, sandboxed Lua plugins and server-rendered Svelte themes.

[![CI](https://github.com/mostafa-kheibary/fuse/actions/workflows/ci.yml/badge.svg)](https://github.com/mostafa-kheibary/fuse/actions/workflows/ci.yml)
[![Docker](https://github.com/mostafa-kheibary/fuse/actions/workflows/docker.yml/badge.svg)](https://hub.docker.com/r/mostafakheibary/fuse)
[![npm](https://img.shields.io/npm/v/@fuse-cms/cli?label=%40fuse-cms%2Fcli)](https://www.npmjs.com/package/@fuse-cms/cli)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Fuse gives you content types, a blog, media, users and roles, and an admin panel out of the box. Everything
specific to your site goes in **plugins** (Lua: data models, API routes, admin pages, scheduled jobs) and
**themes** (Svelte: the public website, with fields your editors change in a visual theme editor). You install
both by uploading a `.zip` in the admin. The core stays the same on every site.

It runs as one process with an SQLite file by default, so a small site needs nothing but the container. Point
`DATABASE_URL` at PostgreSQL when you outgrow that.

> Fuse is early (0.x). The plugin and theme APIs may still change between minor versions; the
> [changelog](CHANGELOG.md) says what changed and what to do.

## Quick start with Docker

```bash
docker run -d --name fuse -p 3000:3000 \
  -v fuse-data:/app/data \
  -e ADMIN_EMAIL=you@example.com \
  -e ADMIN_PASSWORD=pick-a-long-password \
  mostafakheibary/fuse:latest
```

Open **http://localhost:3000/admin** and sign in with the email and password you set. That is the whole setup:
the database, uploaded media and installed plugins and themes are kept in the `fuse-data` volume, so you can
stop, upgrade and restart the container without losing anything.

What to do next:

1. **Write content**: Content → New article. Publish it and it is available at `/api/v1/content`.
2. **Install a theme** for the public site: Themes → Upload theme (a `.zip` or `.tar.gz`), then Activate. Fuse
   builds it and serves it at http://localhost:3000/. Change its texts and images in the Theme editor.
3. **Add features with a plugin**: Plugins → Upload plugin, then Activate. Scaffold your own with the CLI
   (below).

Upgrade to a newer version:

```bash
docker pull mostafakheibary/fuse:latest
docker rm -f fuse
# then run the same `docker run` command again: your data is in the volume
```

### With Docker Compose

```yaml
# compose.yaml
services:
  fuse:
    image: mostafakheibary/fuse:latest
    ports: ["3000:3000"]
    environment:
      ADMIN_EMAIL: you@example.com
      ADMIN_PASSWORD: pick-a-long-password
    volumes: [fuse-data:/app/data]
    restart: unless-stopped
volumes:
  fuse-data:
```

```bash
docker compose up -d
```

To use PostgreSQL, add `DATABASE_URL: postgres://user:password@host:5432/fuse` to `environment` (this repository's
`docker-compose.postgres.yml` shows a complete setup with a Postgres container). Behind HTTPS, also set
`SECURE_COOKIES: "true"`.

Image tags: `latest` and `X.Y.Z` / `X.Y` are releases, `edge` follows the `main` branch. Images are built for
`linux/amd64` and `linux/arm64`.

## Features

- **Content**: content types with typed fields, drafts, scheduled publishing, revisions with restore,
  categories and tags, relationships, slugs, SEO fields and search. A built-in `article` type covers a blog.
- **Media**: uploads with alt text, served from `/media`.
- **People**: users, roles and fine-grained permissions; an audit log of who changed what.
- **Plugins** in Lua 5.4: register data models (tables are created for you), REST routes, admin pages and
  widgets, settings, permissions, event handlers and cron jobs. Each plugin declares the capabilities it needs,
  and the sandbox enforces them with instruction, time and memory limits.
- **Themes** in Svelte 5: compiled ahead of time and rendered on the server, then hydrated in the browser. Every
  `cms.field(...)` in a theme becomes an editable field in the admin, with drafts, preview, publish and history.
- **REST API** under `/api/v1` with cookie or bearer-token auth, used by the admin itself.
- **One binary, one data folder**: SQLite by default, PostgreSQL through `DATABASE_URL`, everything the server
  writes under `DATA_DIR`.

## Configuration

Fuse is configured with environment variables. All are optional.

| Variable | Default | What it does |
|---|---|---|
| `DATABASE_URL` | `sqlite://<DATA_DIR>/fuse.db` | `sqlite://path/to/file.db` or `postgres://user:password@host:5432/db` |
| `ADMIN_EMAIL`, `ADMIN_PASSWORD` | unset | Creates this administrator at startup if no user has that email. Never changes an existing user. Password: 8+ characters. |
| `DATA_DIR` | `./data` (`/app/data` in Docker) | Database file, media, installed plugins and themes |
| `BIND_ADDR` | `0.0.0.0:3000` | Address and port the server listens on |
| `SECURE_COOKIES` | `false` | Set to `true` when Fuse is served over HTTPS |
| `SESSION_TTL_HOURS` | `168` | How long a sign-in lasts |
| `DB_MAX_CONNECTIONS` | `10` | Database connection pool size |
| `RUST_LOG` | `info` | Log level, e.g. `info,cms_plugins=debug` |
| `LOG_FORMAT` | `text` | `json` for structured logs |

Without `ADMIN_EMAIL`, the first account registered through `POST /api/v1/auth/register` becomes the
administrator. See [deployment](docs/deployment.md) for reverse proxies, backups and upgrades.

## Build extensions with the CLI

The `cms` command scaffolds, tests and installs plugins and themes. It needs Node 20.6 or newer.

```bash
npm install -g @fuse-cms/cli

cms init my-site && cd my-site
cms plugin create reviews --template entity     # also: basic, api, admin-dashboard, worker, fullstack-svelte, content-type
cms plugin test reviews                         # runs tests/*.lua against a mock of the cms API
cms theme create my-theme

# install into a running Fuse (Docker or local)
export CMS_URL=http://localhost:3000 CMS_EMAIL=you@example.com CMS_PASSWORD=pick-a-long-password
cms plugin install plugins/reviews --activate
cms theme install themes/my-theme --activate
```

`cms dev` runs a local server and re-uploads a plugin or theme every time you save it.

A plugin's routes live under `/api/p/<plugin-id>/`:

```lua
-- plugins/reviews/main.lua
cms.permissions.register("reviews.write", "Write reviews")

cms.entities.register({
  name = "review",
  fields = {
    id = { type = "uuid", primary = true },
    rating = { type = "integer", required = true },
    body = { type = "text" },
  },
})

cms.routes.get("/reviews", function(ctx)
  return ctx.json(cms.db.review.find_many({ order_by = "created_at desc", limit = 20 }))
end)

cms.routes.post("/reviews", { permission = "reviews.write" }, function(ctx)
  return ctx.json(cms.db.review.create(ctx.body), 201)
end)
```

Guides: [getting started](docs/getting-started.md), [plugin API](docs/plugin-api.md), [themes](docs/themes.md).
The `types/` folder has Lua language-server definitions for the whole `cms` API, so editors autocomplete it.

## Run from source

You need Rust (stable) and Node 20.6+.

```bash
git clone https://github.com/mostafa-kheibary/fuse.git && cd fuse
cp .env.example .env
npm install && npm run build:admin
cargo run -p cms-cli -- dev          # http://localhost:3000/admin
```

`npm run dev:admin` serves the admin with hot reload on http://localhost:5173/admin/.
[CONTRIBUTING.md](CONTRIBUTING.md) covers tests, checks and the repository layout.

## Repository layout

```
apps/admin/              Svelte admin panel, served at /admin
crates/
  cms-core/              config, database layer, auth, content, media, events, REST API
  cms-plugins/           Lua runtime and plugin manager
  cms-themes/            theme registry, server-side rendering, theme editor
  cms-server/            the server binary
  cms-cli/               the `cms` command line
packages/                published to npm
  cli/                   @fuse-cms/cli: launcher for the native binaries, plus the admin UI
  theme/                 @fuse-cms/theme: runtime API imported by themes
  theme-tooling/         @fuse-cms/theme-tooling: theme compiler and SSR worker
types/                   Lua definitions of the `cms` API
docs/                    documentation
scripts/                 release and publish scripts
```

## Documentation

| Guide | For |
|---|---|
| [Getting started](docs/getting-started.md) | Running Fuse, the CLI, your first plugin |
| [Plugin API](docs/plugin-api.md) | Everything a Lua plugin can call |
| [Themes](docs/themes.md) | Building a Svelte theme and its editable fields |
| [Deployment](docs/deployment.md) | Configuration, Docker, reverse proxy, backups, upgrades |
| [Architecture](docs/architecture.md) | How the crates and packages fit together |
| [Releasing](docs/releasing.md) | How versions are cut and published (maintainers) |

## Contributing

Bug reports, fixes and plugin API ideas are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) to set up the
repository, and open an issue before starting a large change. Everyone taking part follows the
[code of conduct](CODE_OF_CONDUCT.md).

Found a security problem? Report it privately as described in [SECURITY.md](SECURITY.md).

## License

[MIT](LICENSE)
