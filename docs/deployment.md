# Deployment

## Build
```bash
cms build                 # validates plugins, builds components, themes, admin UI, release server
```
Artifacts: `target/release/cms-server`, `apps/admin/dist`, `themes/*/dist`.

## Configuration
| Variable | Default |
|---|---|
| `DATABASE_URL` | `sqlite://<DATA_DIR>/fuse.db`. Set `postgres://user:password@host:5432/db` for PostgreSQL. |
| `ADMIN_EMAIL` / `ADMIN_PASSWORD` | unset. When both are set, the server creates this administrator at startup if no user has that email (password: 8+ characters). An existing user is never changed. |
| `BIND_ADDR` | `0.0.0.0:3000` |
| `DATA_DIR` | `./data` (database, media, installed plugins and themes, caches) |
| `ADMIN_DIR` | `./admin/dist` (set by the npm package and the Docker image) |
| `FUSE_SSR_WORKER` | path to `ssr-worker.mjs`; found automatically in the repo, an npm install and the Docker image |

Use real secrets (never the example passwords) via your orchestrator's secret store.

## Run
```bash
cms db migrate && cms start
```
## Docker
The image `mostafakheibary/fuse` (linux/amd64 and linux/arm64) runs as a non-root user and keeps everything it
writes in `/app/data`. Mount a named volume there (`-v fuse-data:/app/data`); a bind-mounted host folder must be
writable by uid 10001. The README has a one-command quick start.

To build from this checkout instead, `docker compose up -d` uses `docker-compose.yml` (SQLite in the `fuse-data`
volume); add `-f docker-compose.postgres.yml` to run with Postgres 17. The `Docker` GitHub workflow publishes the
image: `edge` on every push to `main`, version tags and `latest` on every release tag.

## Operations
- Health check: `GET /healthz`. Logs are structured; set `RUST_LOG=info`.
- Reverse proxy: terminate TLS in nginx/Caddy and forward to `BIND_ADDR`; pass `X-Forwarded-*` headers.
- Backup: the `DATA_DIR` directory. On SQLite it contains the database (`fuse.db`; copy it with `sqlite3 data/fuse.db ".backup backup.db"` while the server runs). On PostgreSQL also run `pg_dump $DATABASE_URL`, and restore with `psql`/`pg_restore`, then `cms db migrate`.
- SQLite suits a single server. Use PostgreSQL when several server instances share one database.
- Plugins and themes are installed by uploading a `.zip` or `.tar.gz` (not RAR) in the admin or with
  `cms plugin install` / `cms theme install`; the server keeps them in `DATA_DIR/plugins` and `DATA_DIR/themes`.
  Theme uploads need Node on the server (it builds themes and renders them).
- Plugins: treat third-party plugins as untrusted. Review requested permissions on activation; the Lua sandbox is not
  an OS boundary, so consider running the CMS under a restricted user/container.
- Upgrade: deploy the new binary, run `cms db migrate`, restart. Deactivating a plugin never drops its data.
