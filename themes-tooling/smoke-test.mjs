// node smoke-test.mjs <theme-dir>  : builds nothing, spawns the SSR worker and renders each page of the storefront theme.
import { spawn } from "node:child_process";
import path from "node:path";
import readline from "node:readline";
import { queryKey } from "./packages/theme/index.js";
const themeDir = path.resolve(process.argv[2] || "../themes/storefront");
const w = spawn("node", [new URL("./ssr-worker.mjs", import.meta.url).pathname], { stdio: ["pipe", "pipe", "inherit"] });
const rl = readline.createInterface({ input: w.stdout });
const pending = new Map();
rl.on("line", (l) => { const m = JSON.parse(l); pending.get(m.id)?.(m); });
let n = 0;
const call = (msg) => new Promise((r) => { const id = ++n; pending.set(id, r); w.stdin.write(JSON.stringify({ id, ...msg }) + "\n"); });
const prod = { id: "p1", slug: "linen-shirt", title: "Linen <Shirt>", description: "<p>Soft</p>", price: 4900, compare_at_price: 6900, stock: 3, images: ["/a.jpg"], category: { slug: "clothing", name: "Clothing" } };
const cats = [{ slug: "clothing", name: "Clothing" }];
const data = {
  [queryKey("data", "plugin:shop/products", { featured: true, limit: 8 })]: { items: [prod], total: 1 },
  [queryKey("data", "plugin:shop/categories", {})]: cats,
  [queryKey("data", "plugin:shop/products/linen-shirt", {})]: prod,
  [queryKey("data", "plugin:shop/products", { limit: 12, offset: 0 })]: { items: [prod], total: 30 },
};
let fail = 0;
const check = (name, ok) => { console.log(ok ? "ok  " : "FAIL", name); if (!ok) fail++; };
const render = (page, props, d = data, fields = {}) => call({ op: "render", theme_dir: themeDir, page, props, ctx: { fields, data: d, request: {}, site: {} } });

let r = await render("Home", {}, data, { "home.hero.title": "Custom Title" });
check("Home renders", r.ok && r.misses.length === 0 && r.body.includes("Custom Title") && r.body.includes("Linen &lt;Shirt>") && r.body.includes("$49.00") && r.body.includes("Free shipping"));

r = await render("Home", {}, {});
check("Home with no data reports misses + skeleton", r.ok && r.misses.length === 2);
r = await render("Shop", { query: {} });
check("Shop renders with pagination", r.ok && r.body.includes("Linen") && r.body.includes("Next"));
r = await render("Category", { params: { slug: "clothing" }, query: {} }, {});
check("Category misses", r.ok && r.misses.some((m) => m.opts.category === "clothing"));
r = await render("Product", { params: { slug: "linen-shirt" } });
check("Product + JSON-LD", r.ok && r.head.includes("application/ld+json") && r.head.includes("InStock") && r.body.includes("Only 3 left") && r.body.includes("Add to cart"));
r = await render("Cart", {}); check("Cart", r.ok);
r = await render("Checkout", {}); check("Checkout", r.ok);
r = await render("Order", { params: { number: "SH-1" }, query: {} }); check("Order", r.ok);
r = await render("OrderLookup", {}); check("OrderLookup", r.ok);
r = await render("NotFound", {}); check("NotFound 404", r.ok && r.response?.status === 404);
r = await render("Page", { params: { slug: "about" } }, { [queryKey("get", "page", { slug: "about" })]: { title: "About us", body: "<p>Hi</p>" } });
check("Page", r.ok && r.body.includes("About us"));
r = await render("Blog", { query: {} }); check("Blog", r.ok);
w.stdin.end();
process.exit(fail ? 1 : 0);
