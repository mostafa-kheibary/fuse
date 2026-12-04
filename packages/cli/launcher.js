#!/usr/bin/env node
// Launcher for the native `cms` binary.
//
// The binary lives in a per-platform package (@fuse-cms/cli-<os>-<cpu>) that npm installs through
// optionalDependencies. This script finds it, points it at the admin UI and theme tooling that were
// installed alongside it, and runs it with the same arguments.
import { spawnSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { createRequire } from "node:module";
import path from "node:path";
import { fileURLToPath } from "node:url";

const require = createRequire(import.meta.url);
const here = path.dirname(fileURLToPath(import.meta.url));
const platformPackage = `@fuse-cms/cli-${process.platform}-${process.arch}`;
const exe = process.platform === "win32" ? "cms.exe" : "cms";

function findBinary() {
  if (process.env.FUSE_CLI_BIN) return process.env.FUSE_CLI_BIN;
  try {
    return require.resolve(`${platformPackage}/bin/${exe}`);
  } catch {
    return null;
  }
}

// A setting counts as chosen by the user if it is in the environment or in ./.env (which `cms` loads itself).
const dotenv = existsSync(".env") ? readFileSync(".env", "utf8") : "";
const userSet = (key) => Boolean(process.env[key]) || new RegExp(`^\\s*${key}\\s*=`, "m").test(dotenv);

function bundledDefaults() {
  const env = {};
  const admin = path.join(here, "admin");
  if (!userSet("ADMIN_DIR") && !existsSync("admin/dist") && existsSync(admin)) env.ADMIN_DIR = admin;
  try {
    const tooling = path.dirname(require.resolve("@fuse-cms/theme-tooling/package.json"));
    if (!userSet("THEMES_TOOLING_DIR")) env.THEMES_TOOLING_DIR = tooling;
    if (!userSet("FUSE_SSR_WORKER")) env.FUSE_SSR_WORKER = path.join(tooling, "ssr-worker.mjs");
  } catch {
    // theme tooling not installed: the CLI reports that itself when a theme command needs it
  }
  return env;
}

const binary = findBinary();
if (!binary) {
  console.error(
    `@fuse-cms/cli has no prebuilt binary for ${process.platform}-${process.arch}.\n` +
      `Expected the package ${platformPackage}. If your platform is supported, reinstall without --no-optional.\n` +
      `Otherwise build from source (cargo build --release -p cms-cli -p cms-server) and set FUSE_CLI_BIN.`,
  );
  process.exit(1);
}

const result = spawnSync(binary, process.argv.slice(2), {
  stdio: "inherit",
  env: { ...process.env, ...bundledDefaults() },
});
if (result.error) {
  console.error(`failed to run ${binary}: ${result.error.message}`);
  process.exit(1);
}
if (result.signal) process.kill(process.pid, result.signal);
process.exit(result.status ?? 1);
