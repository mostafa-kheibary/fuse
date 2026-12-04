// Builds the fixture theme, then renders it through the SSR worker the same way the server does.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import readline from "node:readline";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { buildTheme } from "../build.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));
const theme = path.join(here, "fixture");

test("build writes pages, fields and a manifest", async () => {
  const { build, fields } = await buildTheme(theme);
  assert.deepEqual(build.pages, ["Home"]);
  assert.equal(fields[0].key, "home.hero.title");
  assert.equal(fields[0].default, "Default title");
  for (const f of ["server/Home.js", "client/Home.js", "fields.json", "build.json"]) {
    assert.ok(fs.existsSync(path.join(theme, "dist", f)), `missing dist/${f}`);
  }
});

test("ssr worker renders a built page with field values", async () => {
  const worker = spawn(process.execPath, [path.join(here, "..", "ssr-worker.mjs")], { stdio: ["pipe", "pipe", "ignore"] });
  try {
    const lines = readline.createInterface({ input: worker.stdout });
    const reply = new Promise((resolve) => lines.once("line", (l) => resolve(JSON.parse(l))));
    const ctx = { fields: { "home.hero.title": "Hello from the test" } };
    worker.stdin.write(JSON.stringify({ id: 1, op: "render", theme_dir: theme, page: "Home", props: {}, ctx }) + "\n");
    const res = await reply;
    assert.equal(res.ok, true, res.error);
    assert.match(res.body, /Hello from the test/);
  } finally {
    worker.kill();
  }
});
