// Shared helpers: shop API access, money formatting, data loading that works
// both with server-side data providers (cms.data) and client-side fetching.
import { cms } from "@cms/theme";

export const API = "/api/p/shop";

export function currency() {
  return cms.field("store.currency", { label: "Currency (ISO code)", type: "text", default: "USD", group: "Store" }).value || "USD";
}

/** Integer cents -> "$12.50" */
export function money(cents, cur) {
  const n = Number(cents || 0) / 100;
  try {
    return new Intl.NumberFormat("en-US", { style: "currency", currency: cur || currency() }).format(n);
  } catch {
    return n.toFixed(2) + " " + (cur || "");
  }
}

export function qs(params) {
  const p = new URLSearchParams();
  for (const [k, v] of Object.entries(params || {})) {
    if (v !== undefined && v !== null && v !== "" && v !== false) p.set(k, String(v));
  }
  const s = p.toString();
  return s ? "?" + s : "";
}

export async function api(path, opts = {}) {
  const res = await fetch(API + path, {
    method: opts.method || "GET",
    headers: opts.body ? { "content-type": "application/json" } : undefined,
    body: opts.body ? JSON.stringify(opts.body) : undefined,
    credentials: "same-origin",
  });
  let data = null;
  try { data = await res.json(); } catch { /* empty */ }
  if (!res.ok) {
    const msg = (data && (data.error?.message || data.error || data.message)) || `Request failed (${res.status})`;
    const err = new Error(typeof msg === "string" ? msg : JSON.stringify(msg));
    err.status = res.status;
    err.data = data;
    throw err;
  }
  return data;
}

// name -> client-side equivalent of the server data provider
export function clientFetch(name, params = {}) {
  switch (name) {
    case "shop.products": return api("/products" + qs(params));
    case "shop.product": return api("/products/" + encodeURIComponent(params.slug));
    case "shop.categories": return api("/categories");
    default: return Promise.reject(new Error("unknown data " + name));
  }
}

/** First image of a product as a URL string ("" when none). */
export function imgUrl(p, i = 0) {
  const im = p && p.images && p.images[i];
  if (!im) return "";
  return typeof im === "string" ? im : im.url || im.src || "";
}

export function inStock(p) {
  if (!p) return false;
  if (p.stock === null || p.stock === undefined) return true;
  return Number(p.stock) > 0;
}

export function categoryName(c) {
  if (!c) return "";
  return typeof c === "string" ? c : c.name || c.slug || "";
}
export function categorySlug(c) {
  if (!c) return "";
  return typeof c === "string" ? c : c.slug || "";
}

export function normList(v) {
  if (!v) return { items: [], total: 0 };
  if (Array.isArray(v)) return { items: v, total: v.length };
  return { items: v.items || [], total: v.total ?? (v.items || []).length };
}

/** Logical name -> built-in loopback provider target ("plugin:shop/...") + query params. */
export function providerTarget(name, params = {}) {
  switch (name) {
    case "shop.product": return ["plugin:shop/products/" + encodeURIComponent(params.slug), {}];
    case "shop.categories": return ["plugin:shop/categories", {}];
    case "shop.config": return ["plugin:shop/config", {}];
    default: return ["plugin:shop/products", params];
  }
}
