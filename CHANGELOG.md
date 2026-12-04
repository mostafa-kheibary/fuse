# Changelog

All notable changes to Fuse are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/). While Fuse is 0.x, minor versions may include breaking changes;
they are listed under **Changed** with what you need to do.

## [Unreleased]

### Added
- SQLite support, and SQLite as the default database. `DATABASE_URL` alone switches to PostgreSQL
  (`postgres://...`); the schema and every query are the same on both.
- `ADMIN_EMAIL` / `ADMIN_PASSWORD`: the server creates this administrator at startup if no user has that email.
- Install plugins and themes by uploading a `.zip` or `.tar.gz` in the admin (Plugins / Themes → Upload) or with
  `cms plugin install` and the new `cms theme install`. Re-uploading an installed id upgrades it and keeps its
  data. Uploaded themes are built on the server.
- `DELETE /api/v1/themes/:id` to remove an inactive theme.
- Docker image for linux/amd64 and linux/arm64, published to Docker Hub as `mostafakheibary/fuse`.
- npm packages: `@fuse-cms/cli` (the `cms` and `cms-server` binaries and the admin UI), `@fuse-cms/theme` and
  `@fuse-cms/theme-tooling`.
- One-command releases: `npm run release -- <patch|minor|major>`.

### Changed
- Repository layout: the admin UI moved to `apps/admin`, theme tooling to `packages/theme-tooling`, and the theme
  runtime is now published as `@fuse-cms/theme` (was `@cms/theme`). Update theme imports.
- Search is a case-insensitive text match on title, excerpt and data (replaces PostgreSQL full-text search).
- Timestamps in API responses use UTC with millisecond precision (`2026-01-02T03:04:05.006Z`).
- Plugin entity fields: `decimal` is stored as a floating-point number. Plugin SQL migrations must be portable
  to run on both databases; see [docs/plugin-api.md](docs/plugin-api.md).
- Uninstalling a plugin deletes its files; `?purge=1` still controls whether its tables and settings are dropped.

### Removed
- `PLUGINS_DIR` and `THEMES_DIR`. Installed plugins and themes live under `DATA_DIR`.
- The bundled example shop plugin and storefront theme: the repository is the core only.

[Unreleased]: https://github.com/mostafa-kheibary/fuse/commits/main
