# @fuse-cms/cli

Installs the Fuse CMS toolchain: the `cms` CLI, the `cms-server` binary, the admin UI and the theme tooling.

```bash
npm install -g @fuse-cms/cli
cms init my-site && cd my-site
cms db migrate
cms dev
```

## How this package works

The CLI and server are native binaries built from the Rust crates in this repository. npm cannot ship one
binary for every platform, so the release publishes one small package per platform
(`@fuse-cms/cli-linux-x64`, `@fuse-cms/cli-darwin-arm64`, ...) and lists them all here as
`optionalDependencies`. npm installs only the one that matches your machine, and `launcher.js` runs it.

Supported: Linux x64/arm64 (glibc), macOS x64/arm64, Windows x64.

Set `FUSE_CLI_BIN=/path/to/cms` to run a binary you built yourself.
