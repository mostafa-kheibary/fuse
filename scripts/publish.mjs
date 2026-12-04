#!/usr/bin/env node
// Publish every npm package at the current version:  node scripts/publish.mjs [--dry-run] [--tag next]
//
// Run by .github/workflows/release.yml after the binaries are built. Expects:
//   dist/binaries/<rust-target>/{cms,cms-server}[.exe]   one directory per entry in scripts/targets.mjs
//   apps/admin/dist                                      built admin UI (npm run build:admin)
//
// Order matters: a package is published only after everything it depends on.
//   1. @fuse-cms/cli-<os>-<cpu>   one per platform, holds the native binaries
//   2. @fuse-cms/theme
//   3. @fuse-cms/theme-tooling
//   4. @fuse-cms/cli              launcher + admin UI; optionalDependencies on every platform package
// Versions that are already on the registry are skipped, so a failed run can simply be started again.
import { execFileSync, spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { BINARIES, SCOPE, TARGETS } from "./targets.mjs";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
process.chdir(root);

const args = process.argv.slice(2);
const dryRun = args.includes("--dry-run");
const distTag = args.includes("--tag") ? args[args.indexOf("--tag") + 1] : "latest";
const binariesDir = path.join("dist", "binaries");
const stageDir = path.join("dist", "npm");
const fail = (msg) => { console.error(`publish: ${msg}`); process.exit(1); };

const readJson = (file) => JSON.parse(fs.readFileSync(file, "utf8"));
const writeJson = (file, data) => fs.writeFileSync(file, JSON.stringify(data, null, 2) + "\n");
const version = readJson("package.json").version;

function isPublished(name) {
  const r = spawnSync("npm", ["view", `${name}@${version}`, "version"], { encoding: "utf8", shell: process.platform === "win32" });
  return r.status === 0 && r.stdout.trim() === version;
}

function publish(dir) {
  const { name } = readJson(path.join(dir, "package.json"));
  if (!dryRun && isPublished(name)) return console.log(`publish: ${name}@${version} already published, skipping`);
  console.log(`publish: ${name}@${version}${dryRun ? " (dry run)" : ""}`);
  // absolute path: npm reads a bare "packages/theme" as the GitHub repository packages/theme
  const cmd = ["publish", path.resolve(dir), "--access", "public", "--tag", distTag];
  if (dryRun) cmd.push("--dry-run");
  execFileSync("npm", cmd, { stdio: "inherit", shell: process.platform === "win32" });
}

// ---- 1. platform packages ----
fs.rmSync(stageDir, { recursive: true, force: true });
const cliSource = readJson("packages/cli/package.json");
const platformPackages = [];
for (const t of TARGETS) {
  const name = `${SCOPE}/cli-${t.os}-${t.cpu}`;
  const dir = path.join(stageDir, `cli-${t.os}-${t.cpu}`);
  const ext = t.os === "win32" ? ".exe" : "";
  fs.mkdirSync(path.join(dir, "bin"), { recursive: true });
  for (const bin of BINARIES) {
    const from = path.join(binariesDir, t.rust, bin + ext);
    if (!fs.existsSync(from)) fail(`missing ${from} (build it with: cargo build --release --target ${t.rust} -p cms-cli -p cms-server)`);
    const to = path.join(dir, "bin", bin + ext);
    fs.copyFileSync(from, to);
    fs.chmodSync(to, 0o755); // CI artifacts lose the executable bit
  }
  writeJson(path.join(dir, "package.json"), {
    name,
    version,
    description: `Fuse CMS binaries for ${t.os}-${t.cpu}. Install @fuse-cms/cli instead of this package.`,
    license: cliSource.license,
    os: [t.os],
    cpu: [t.cpu],
    files: ["bin"],
    repository: cliSource.repository,
    publishConfig: { access: "public" },
  });
  platformPackages.push({ name, dir });
}

// ---- 4. the cli package, staged so the source tree stays free of generated files ----
if (!fs.existsSync("apps/admin/dist/index.html")) fail("apps/admin/dist is missing (run: npm run build:admin)");
const cliDir = path.join(stageDir, "cli");
fs.cpSync("packages/cli", cliDir, { recursive: true, filter: (src) => !src.includes("node_modules") });
fs.cpSync("apps/admin/dist", path.join(cliDir, "admin"), { recursive: true });
writeJson(path.join(cliDir, "package.json"), {
  ...cliSource,
  version,
  optionalDependencies: Object.fromEntries(platformPackages.map((p) => [p.name, version])),
});

for (const pkg of ["packages/theme", "packages/theme-tooling"]) {
  if (readJson(path.join(pkg, "package.json")).version !== version) fail(`${pkg} is not at ${version}; run npm run release`);
}

for (const p of platformPackages) publish(p.dir);
publish("packages/theme");
publish("packages/theme-tooling");
publish(cliDir);
console.log(`publish: done (${version})`);
