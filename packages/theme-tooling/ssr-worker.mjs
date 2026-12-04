#!/usr/bin/env node
// Persistent SSR worker. Protocol: newline-delimited JSON on stdin/stdout.
//   -> {id, op:"render", theme_dir, page, props, ctx}
//   <- {id, ok:true, head, body, misses:[...], response:{status?,redirect?}}
//   <- {id, ok:false, error}
//   -> {id, op:"ping"} / {op:"invalidate"}
// Rendering is fully synchronous, and the request context is installed on
// globalThis only for the duration of that synchronous call, so requests can
// never observe each other's data.
import readline from "node:readline";
import fs from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";

const cache = new Map(); // file -> {mtime, mod}

async function loadPage(themeDir, page) {
  if (!/^[A-Za-z0-9_-]+$/.test(page)) throw new Error("invalid page name");
  const file = path.join(themeDir, "dist", "server", page + ".js");
  const mtime = fs.statSync(file).mtimeMs;
  const hit = cache.get(file);
  if (hit && hit.mtime === mtime) return hit.mod;
  const mod = await import(pathToFileURL(file).href + "?v=" + mtime);
  cache.set(file, { mtime, mod });
  return mod;
}

async function handle(msg) {
  if (msg.op === "ping") return { ok: true };
  if (msg.op === "invalidate") { cache.clear(); return { ok: true }; }
  if (msg.op !== "render") throw new Error("unknown op " + msg.op);
  const mod = await loadPage(msg.theme_dir, msg.page);
  const ctx = { fields: {}, data: {}, request: {}, site: {}, user: null, ...msg.ctx, misses: [], response: null };
  const prev = globalThis.__CMS_CTX__;
  globalThis.__CMS_CTX__ = ctx;
  try {
    const out = mod.default(msg.props || {});
    return { ok: true, head: out.head, body: out.body, misses: ctx.misses, response: ctx.response };
  } finally {
    globalThis.__CMS_CTX__ = prev;
  }
}

const rl = readline.createInterface({ input: process.stdin, crlfDelay: Infinity });
rl.on("line", (line) => {
  if (!line.trim()) return;
  let msg;
  try { msg = JSON.parse(line); } catch { return; }
  handle(msg).then(
    (r) => process.stdout.write(JSON.stringify({ id: msg.id, ...r }) + "\n"),
    (e) => process.stdout.write(JSON.stringify({ id: msg.id, ok: false, error: String(e && e.stack || e) }) + "\n"),
  );
});
rl.on("close", () => process.exit(0));
console.error("[ssr-worker] ready");
