#!/usr/bin/env node
// Fuse theme build tool.
//   fuse-theme-build <theme-dir> [--no-minify]
// Compiles src/pages/*.svelte into:
//   dist/server/<Page>.js   self-contained SSR module (default export: props => {head, body})
//   dist/client/<Page>.js   hydration bundle (code-split chunks next to it)
//   dist/assets/*.css       copied from src/styles
//   dist/fields.json        editable field metadata extracted from `cms.field(...)` calls
//   dist/build.json         build manifest (pages, hash)
import fs from "node:fs";
import path from "node:path";
import crypto from "node:crypto";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";
import { compile, compileModule, parse } from "svelte/compiler";
import * as esbuild from "esbuild";

const here = path.dirname(fileURLToPath(import.meta.url));
// The theme runtime and Svelte are resolved from this package, so a theme needs no node_modules of its own.
const RUNTIME = fileURLToPath(import.meta.resolve("@fuse-cms/theme"));
const NODE_PATHS = createRequire(import.meta.url).resolve.paths("svelte") ?? [];

function walkFiles(dir, ext, out = []) {
  if (!fs.existsSync(dir)) return out;
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) walkFiles(p, ext, out);
    else if (p.endsWith(ext)) out.push(p);
  }
  return out;
}

function sveltePlugin(generate) {
  return {
    name: "svelte",
    setup(build) {
      build.onLoad({ filter: /\.svelte$/ }, async (args) => {
        const source = fs.readFileSync(args.path, "utf8");
        try {
          const r = compile(source, { filename: args.path, generate, css: "injected", dev: false });
          return {
            contents: r.js.code + `\n//# sourceMappingURL=data:application/json;base64,${Buffer.from(JSON.stringify(r.js.map)).toString("base64")}`,
            loader: "js",
            warnings: r.warnings.filter((w) => w.code !== "state_referenced_locally").map((w) => ({ text: w.message, location: w.start ? { file: args.path, line: w.start.line, column: w.start.column } : null })),
          };
        } catch (e) {
          return { errors: [{ text: e.message, location: e.start ? { file: args.path, line: e.start.line, column: e.start.column } : null }] };
        }
      });
      build.onLoad({ filter: /\.svelte\.(js|ts)$/ }, (args) => {
        const r = compileModule(fs.readFileSync(args.path, "utf8"), { filename: args.path, generate });
        return { contents: r.js.code, loader: "js" };
      });
    },
  };
}

// ---------- field extraction ----------
function evalNode(n) {
  switch (n.type) {
    case "Literal": return n.value;
    case "TemplateLiteral": return n.quasis.map((q) => q.value.cooked).join("");
    case "UnaryExpression": { const v = evalNode(n.argument); return n.operator === "-" ? -v : n.operator === "!" ? !v : v; }
    case "ArrayExpression": return n.elements.map(evalNode);
    case "ObjectExpression": {
      const o = {};
      for (const p of n.properties) {
        if (p.type !== "Property") continue;
        const k = p.key.type === "Identifier" ? p.key.name : p.key.value;
        o[k] = evalNode(p.value);
      }
      return o;
    }
    default: throw new Error("cms.field metadata must be statically analysable (found " + n.type + ")");
  }
}

function isCmsField(n) {
  return n && n.type === "CallExpression" && n.callee.type === "MemberExpression" && !n.callee.computed &&
    n.callee.object.type === "Identifier" && n.callee.object.name === "cms" && n.callee.property.name === "field";
}

function visit(node, fn) {
  if (!node || typeof node !== "object") return;
  if (Array.isArray(node)) return node.forEach((c) => visit(c, fn));
  if (typeof node.type === "string") fn(node);
  for (const k of Object.keys(node)) {
    if (k === "loc" || k === "start" || k === "end") continue;
    const v = node[k];
    if (v && typeof v === "object") visit(v, fn);
  }
}

function extractFields(file, rel, isPage) {
  const out = [];
  const ast = parse(fs.readFileSync(file, "utf8"), { modern: true, filename: file });
  visit(ast, (n) => {
    if (!isCmsField(n)) return;
    const [k, d] = n.arguments;
    if (!k || k.type !== "Literal" || typeof k.value !== "string") throw new Error(`${rel}: cms.field first arg must be a string literal`);
    const def = d ? evalNode(d) : {};
    const parts = k.value.split(".");
    out.push({
      key: k.value,
      label: def.label || parts[parts.length - 1].replace(/[-_]/g, " ").replace(/^./, (c) => c.toUpperCase()),
      type: def.type || "text",
      default: def.default ?? (def.type === "repeater" ? [] : def.type === "boolean" ? false : null),
      group: def.group || (parts.length > 1 ? parts.slice(0, -1).join(".") : "general"),
      description: def.description,
      options: def.options,
      fields: def.fields,
      min: def.min, max: def.max,
      page: isPage ? path.basename(file, ".svelte") : null,
      source: rel,
    });
  });
  return out;
}

// ---------- main ----------
export async function buildTheme(themeDir, opts = {}) {
  themeDir = path.resolve(themeDir);
  const manifest = JSON.parse(fs.readFileSync(path.join(themeDir, "theme.json"), "utf8"));
  const src = path.join(themeDir, "src");
  const dist = path.join(themeDir, "dist");
  const tmp = path.join(dist, ".tmp");
  fs.rmSync(dist, { recursive: true, force: true });
  fs.mkdirSync(tmp, { recursive: true });

  const pages = walkFiles(path.join(src, "pages"), ".svelte");
  if (!pages.length) throw new Error("no pages in src/pages");

  // entries
  const serverEntries = {}, clientEntries = {};
  for (const p of pages) {
    const name = path.basename(p, ".svelte");
    const imp = JSON.stringify(p);
    const s = path.join(tmp, `server-${name}.js`);
    fs.writeFileSync(s, `import { render } from "svelte/server";\nimport Page from ${imp};\nexport default function (props) { const r = render(Page, { props }); return { head: r.head, body: r.body }; }\n`);
    serverEntries[name] = s;
    const c = path.join(tmp, `client-${name}.js`);
    fs.writeFileSync(c, `import { hydrate } from "svelte";\nimport Page from ${imp};\nconst d = JSON.parse(document.getElementById("__CMS_DATA__").textContent);\nhydrate(Page, { target: document.getElementById("app"), props: d.props || {} });\n`);
    clientEntries[name] = c;
  }

  const common = {
    bundle: true, format: "esm", logLevel: "warning", alias: { "@fuse-cms/theme": RUNTIME },
    nodePaths: NODE_PATHS, absWorkingDir: here, sourcemap: false,
    loader: { ".css": "empty" },
  };
  await esbuild.build({
    ...common, entryPoints: serverEntries, outdir: path.join(dist, "server"), platform: "node",
    plugins: [sveltePlugin("server")], conditions: ["node"], target: "node20",
    banner: { js: "import { createRequire as __cr } from 'node:module'; const require = __cr(import.meta.url);" },
  });
  await esbuild.build({
    ...common, entryPoints: clientEntries, outdir: path.join(dist, "client"), platform: "browser",
    plugins: [sveltePlugin("client")], conditions: ["browser"], splitting: true, minify: opts.minify !== false,
    entryNames: "[name]", chunkNames: "chunks/[name]-[hash]", target: "es2020",
  });

  // styles & static
  for (const f of walkFiles(path.join(src, "styles"), ".css")) {
    fs.mkdirSync(path.join(dist, "assets"), { recursive: true });
    fs.copyFileSync(f, path.join(dist, "assets", path.basename(f)));
  }

  // fields
  const fields = [];
  const seen = new Map();
  for (const f of walkFiles(src, ".svelte")) {
    const rel = path.relative(themeDir, f);
    const isPage = f.startsWith(path.join(src, "pages"));
    for (const fl of extractFields(f, rel, isPage)) {
      if (seen.has(fl.key)) {
        // same key used in several places: keep the first, remember extra pages
        const first = seen.get(fl.key);
        (first.also_on ||= []).push(fl.page || fl.source);
        continue;
      }
      seen.set(fl.key, fl);
      fields.push(fl);
    }
  }
  const clean = (o) => JSON.parse(JSON.stringify(o));
  fs.writeFileSync(path.join(dist, "fields.json"), JSON.stringify(clean({ theme: manifest.id, fields }), null, 2));

  fs.rmSync(tmp, { recursive: true, force: true });
  const hash = crypto.createHash("sha1");
  for (const f of walkFiles(dist, ".js").sort()) hash.update(fs.readFileSync(f));
  const build = {
    theme: manifest.id, version: manifest.version, built_at: new Date().toISOString(),
    hash: hash.digest("hex").slice(0, 12),
    pages: pages.map((p) => path.basename(p, ".svelte")),
    stylesheets: fs.existsSync(path.join(dist, "assets")) ? fs.readdirSync(path.join(dist, "assets")).filter((x) => x.endsWith(".css")) : [],
  };
  fs.writeFileSync(path.join(dist, "build.json"), JSON.stringify(build, null, 2));
  return { build, fields };
}

// Run as a command (directly or through the npm bin symlink), not when imported.
if (process.argv[1] && fileURLToPath(import.meta.url) === fs.realpathSync(process.argv[1])) {
  const dir = process.argv[2];
  if (!dir) { console.error("usage: fuse-theme-build <theme-dir>"); process.exit(2); }
  buildTheme(dir, { minify: !process.argv.includes("--no-minify") })
    .then(({ build, fields }) => console.log(`built theme ${build.theme}: ${build.pages.length} pages, ${fields.length} fields, hash ${build.hash}`))
    .catch((e) => { console.error(e.message || e); process.exit(1); });
}
