// Platforms the CLI is published for. Keep in sync with the build matrix in .github/workflows/release.yml.
// `os` and `cpu` use Node's names (process.platform / process.arch); npm uses them to pick the right package.
export const TARGETS = [
  { rust: "x86_64-unknown-linux-gnu", os: "linux", cpu: "x64" },
  { rust: "aarch64-unknown-linux-gnu", os: "linux", cpu: "arm64" },
  { rust: "x86_64-apple-darwin", os: "darwin", cpu: "x64" },
  { rust: "aarch64-apple-darwin", os: "darwin", cpu: "arm64" },
  { rust: "x86_64-pc-windows-msvc", os: "win32", cpu: "x64" },
];

export const SCOPE = "@fuse-cms";
export const BINARIES = ["cms", "cms-server"];
