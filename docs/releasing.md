# Releasing

Everything in the repository shares one version: the Rust crates, the admin UI and the npm packages.

## Cut a release

```bash
npm run release -- patch        # 0.1.0 -> 0.1.1; also: minor, major, or an exact version like 1.2.3
```

`scripts/release.mjs` refuses to run unless you are on a clean `main`. It then:

1. writes the new version to `Cargo.toml`, `Cargo.lock`, every `package.json` and `package-lock.json`;
2. commits `release: v<version>` and creates the tag `v<version>`;
3. pushes the commit and the tag.

Add `--no-push` to stop after step 2 and inspect the result.

The tag starts `.github/workflows/release.yml`:

1. **binaries**: builds `cms` and `cms-server` for every platform in `scripts/targets.mjs`;
2. **publish**: builds the admin UI, runs `scripts/publish.mjs`, creates the GitHub release.

## What gets published

| Package | Contents |
|---|---|
| `@fuse-cms/cli-<os>-<cpu>` | the native `cms` and `cms-server` binaries for one platform (generated at release time) |
| `@fuse-cms/theme` | runtime API imported by themes (`packages/theme`) |
| `@fuse-cms/theme-tooling` | theme compiler and SSR worker (`packages/theme-tooling`) |
| `@fuse-cms/cli` | launcher, admin UI, and `optionalDependencies` on every platform package (`packages/cli`) |

npm installs only the platform package that matches the user's machine; `packages/cli/launcher.js` then runs
the binary from it. This is the same layout esbuild and Biome use, and it needs no download at install time.

Packages are published in the order above, so nothing is published before its dependencies. A version that
is already on the registry is skipped, so a failed release can be re-run from the Actions tab.

## One-time setup

1. Create the `fuse-cms` organisation on npmjs.com (it owns the `@fuse-cms` scope).
2. Create an npm automation token that can publish to that scope and save it as the repository secret `NPM_TOKEN`.
3. Optional, public repositories only: set the repository variable `NPM_PROVENANCE=true` to sign packages
   with build provenance.

To publish under another scope, change `SCOPE` in `scripts/targets.mjs` and the `@fuse-cms/` names in
`packages/*/package.json`, `packages/cli/launcher.js` and `packages/theme-tooling/build.mjs`.

## Adding a platform

Add the Rust target to `scripts/targets.mjs` and to the matrix in `.github/workflows/release.yml`.

## Try it without publishing

```bash
cargo build --release -p cms-cli -p cms-server
mkdir -p dist/binaries/<rust-target> && cp target/release/cms target/release/cms-server dist/binaries/<rust-target>/
npm run build:admin
node scripts/publish.mjs --dry-run      # needs a directory for every target; lists what each package would contain
```
