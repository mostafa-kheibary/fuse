#!/usr/bin/env node
// Cut a release:  npm run release -- <patch|minor|major|x.y.z> [--no-push]
//
// Everything in this repo shares one version. This script writes it to every manifest, commits, tags
// `v<version>` and pushes. The tag starts .github/workflows/release.yml, which builds the binaries for
// every platform and publishes the npm packages.
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { SCOPE } from "./targets.mjs";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
process.chdir(root);

const args = process.argv.slice(2);
const bump = args.find((a) => !a.startsWith("--"));
const push = !args.includes("--no-push");
const run = (cmd, ...a) => execFileSync(cmd, a, { stdio: "inherit" });
const out = (cmd, ...a) => execFileSync(cmd, a, { encoding: "utf8" }).trim();
const fail = (msg) => { console.error(`release: ${msg}`); process.exit(1); };

const readJson = (file) => JSON.parse(fs.readFileSync(file, "utf8"));
const writeJson = (file, data) => fs.writeFileSync(file, JSON.stringify(data, null, 2) + "\n");

function nextVersion(current, bump) {
  if (/^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/.test(bump)) return bump;
  const [major, minor, patch] = current.split("-")[0].split(".").map(Number);
  if (bump === "major") return `${major + 1}.0.0`;
  if (bump === "minor") return `${major}.${minor + 1}.0`;
  if (bump === "patch") return `${major}.${minor}.${patch + 1}`;
  fail("usage: npm run release -- <patch|minor|major|x.y.z> [--no-push]");
}

function workspaceDirs() {
  return ["apps", "packages"].flatMap((group) =>
    fs.readdirSync(group).map((name) => path.join(group, name)).filter((dir) => fs.existsSync(path.join(dir, "package.json"))),
  );
}

// ---- checks ----
if (!bump) fail("usage: npm run release -- <patch|minor|major|x.y.z> [--no-push]");
if (out("git", "status", "--porcelain")) fail("working tree is not clean; commit or stash first");
const branch = out("git", "rev-parse", "--abbrev-ref", "HEAD");
if (branch !== "main") fail(`releases are cut from main (you are on ${branch})`);

const current = readJson("package.json").version;
const version = nextVersion(current, bump);
const tag = `v${version}`;
if (out("git", "tag", "--list", tag)) fail(`tag ${tag} already exists`);
console.log(`release: ${current} -> ${version}`);

// ---- npm manifests: version, and exact pins between our own packages ----
for (const file of ["package.json", ...workspaceDirs().map((d) => path.join(d, "package.json"))]) {
  const pkg = readJson(file);
  pkg.version = version;
  for (const field of ["dependencies", "devDependencies", "optionalDependencies"]) {
    for (const name of Object.keys(pkg[field] ?? {})) {
      if (name.startsWith(`${SCOPE}/`)) pkg[field][name] = version;
    }
  }
  writeJson(file, pkg);
}

// ---- Cargo: the workspace version, and the matching entries in Cargo.lock ----
const cargoToml = fs.readFileSync("Cargo.toml", "utf8");
const bumped = cargoToml.replace(/(\[workspace\.package\][^[]*?\nversion = ")[^"]+(")/, `$1${version}$2`);
if (bumped === cargoToml && current !== version) fail("could not find [workspace.package] version in Cargo.toml");
fs.writeFileSync("Cargo.toml", bumped);

let lock = fs.readFileSync("Cargo.lock", "utf8");
for (const crate of fs.readdirSync("crates")) {
  const entry = new RegExp(`(\\[\\[package\\]\\]\\nname = "${crate}"\\nversion = ")[^"]+(")`);
  if (!entry.test(lock)) fail(`crate ${crate} not found in Cargo.lock`);
  lock = lock.replace(entry, `$1${version}$2`);
}
fs.writeFileSync("Cargo.lock", lock);

// ---- package-lock.json records workspace versions too ----
run("npm", "install", "--package-lock-only", "--ignore-scripts", "--no-audit", "--no-fund");

// ---- commit, tag, push ----
run("git", "add", "-A");
run("git", "commit", "-m", `release: ${tag}`);
run("git", "tag", "-a", tag, "-m", tag);
if (push) {
  run("git", "push", "origin", "main", "--follow-tags");
  console.log(`release: pushed ${tag}. GitHub Actions is now building and publishing it.`);
} else {
  console.log(`release: created ${tag} locally. Publish it with: git push origin main --follow-tags`);
}
