# Contributing to Fuse

Thanks for helping. This guide covers how to set up the repository, what a good pull request looks like, and
how changes get released.

## Before you start

- **Bugs:** search the [issues](https://github.com/mostafa-kheibary/fuse/issues) first. If it is new, open one
  with the bug template so it has the version, steps and logs.
- **Features:** open an issue to discuss it before writing a large change. Fuse keeps the core small on purpose:
  most features belong in a plugin or a theme, not in `crates/`.
- **Security problems:** do not open an issue; follow [SECURITY.md](SECURITY.md).

## Set up the repository

You need Rust (stable, via [rustup](https://rustup.rs)) and Node 20.6 or newer. No database server is needed:
Fuse uses SQLite by default.

```bash
git clone https://github.com/mostafa-kheibary/fuse.git && cd fuse
cp .env.example .env
npm install                     # admin UI and the theme packages (npm workspaces)
npm run build:admin
cargo run -p cms-cli -- dev     # server on http://localhost:3000, admin at /admin
```

Log in with the `ADMIN_EMAIL` / `ADMIN_PASSWORD` from your `.env`. For the admin UI with hot reload, run
`npm run dev:admin` and open http://localhost:5173/admin/ (it proxies API calls to the server).

To work against PostgreSQL, set `DATABASE_URL=postgres://user:password@localhost:5432/fuse` in `.env`.

## Where things live

| Change | Directory |
|---|---|
| REST API, auth, content, media, database layer | `crates/cms-core` |
| Lua plugin runtime and the `cms` API | `crates/cms-plugins` (signatures documented in `types/*.lua`) |
| Theme registry, SSR, theme editor | `crates/cms-themes` |
| The `cms` command line | `crates/cms-cli` |
| Admin UI | `apps/admin` (design direction in `apps/admin/DESIGN.md`) |
| Theme runtime and build tool | `packages/theme`, `packages/theme-tooling` |

[docs/architecture.md](docs/architecture.md) explains how the pieces fit together.

## Rules that keep the project working

- **Database code must be portable.** Every query runs on SQLite and PostgreSQL through sqlx's `Any` driver.
  Read the rules at the top of `crates/cms-core/src/db.rs` before adding SQL: TEXT for ids, timestamps and JSON,
  BIGINT for integers and booleans, `$1` placeholders, no database-specific functions.
- **Keep the core app-agnostic.** No shop, blog-theme or site-specific logic in `crates/`.
- **Plugin and theme APIs are public contracts.** A change to `types/*.lua`, `@fuse-cms/theme` or the
  `mount(target, { api })` contract for admin components needs a note in `CHANGELOG.md`.

## Before you open a pull request

```bash
cargo fmt --all
cargo clippy --workspace --all-targets
cargo test --workspace
npm test
npm run check:admin
```

- Keep a pull request to one change, and explain why it is needed, not only what it does.
- Add or update tests for behaviour you change.
- Add a line under **Unreleased** in [CHANGELOG.md](CHANGELOG.md) for anything a user or extension author
  would notice.
- Write commit messages in the imperative ("Add theme delete endpoint"), with detail in the body when useful.

## Releases

Maintainers cut releases with `npm run release -- <patch|minor|major>`. The tag builds the native binaries,
publishes the npm packages and pushes the Docker image. See [docs/releasing.md](docs/releasing.md).

By contributing you agree that your contributions are licensed under the [MIT License](LICENSE), and you agree
to follow the [code of conduct](CODE_OF_CONDUCT.md).
