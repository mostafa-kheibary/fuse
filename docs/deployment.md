# Deployment

## Build
```bash
cms build                 # validates plugins, builds components, themes, admin UI, release server
```
Artifacts: `target/release/cms-server`, `admin/dist`, `themes/*/dist`.

## Configuration
| Variable | Default |
|---|---|
| `DATABASE_URL` | required |
| `BIND_ADDR` | `0.0.0.0:3000` |
| `DATA_DIR` | `./data` (media, caches) |
| `PLUGINS_DIR` / `THEMES_DIR` | `./plugins` / `./themes` |
| `ADMIN_DIR` | `./admin/dist` |

Use real secrets (never the example passwords) via your orchestrator's secret store.

## Run
```bash
cms db migrate && cms start
```
Docker/Compose files are provided at the repo root; mount `data`, `plugins`, `themes` as volumes and run Postgres 17.

## Operations
- Health check: `GET /healthz`. Logs are structured; set `RUST_LOG=info`.
- Reverse proxy: terminate TLS in nginx/Caddy and forward to `BIND_ADDR`; pass `X-Forwarded-*` headers.
- Backup: `pg_dump $DATABASE_URL` plus the `DATA_DIR` directory. Restore with `psql`/`pg_restore`, then `cms db migrate`.
- Plugins: treat third-party plugins as untrusted. Review requested permissions on activation; the Lua sandbox is not
  an OS boundary, so consider running the CMS under a restricted user/container.
- Upgrade: deploy the new binary, run `cms db migrate`, restart. Deactivating a plugin never drops its data.
