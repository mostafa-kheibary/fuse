// Client-side cart persisted in localStorage. Safe to import during SSR
// (state is simply empty there; the header badge hydrates after mount).
const KEY = "fuse_storefront_cart_v1";

function read() {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) || "{}");
    return { items: Array.isArray(v.items) ? v.items : [], coupon: v.coupon || "" };
  } catch {
    return { items: [], coupon: "" };
  }
}

export const cart = $state({ items: [], coupon: "", ready: false });

function persist() {
  try {
    localStorage.setItem(KEY, JSON.stringify({ items: cart.items, coupon: cart.coupon }));
  } catch { /* storage unavailable */ }
}

export function loadCart() {
  if (typeof localStorage === "undefined") return;
  const v = read();
  cart.items = v.items;
  cart.coupon = v.coupon;
  cart.ready = true;
  if (!loadCart.bound) {
    loadCart.bound = true;
    window.addEventListener("storage", (e) => { if (e.key === KEY) { const n = read(); cart.items = n.items; cart.coupon = n.coupon; } });
  }
}

export function count() {
  return cart.items.reduce((n, i) => n + (i.qty || 0), 0);
}

export function addItem(p, qty = 1) {
  loadCart();
  const max = p.stock === null || p.stock === undefined ? 99 : Math.max(0, Number(p.stock));
  const ex = cart.items.find((i) => i.slug === p.slug);
  if (ex) ex.qty = Math.min(max || 99, ex.qty + qty);
  else cart.items.push({ product_id: p.id, slug: p.slug, title: p.title, price: p.price, image: (p.images && (typeof p.images[0] === "string" ? p.images[0] : p.images[0]?.url)) || "", stock: p.stock ?? null, qty: Math.min(max || 99, qty) });
  persist();
}

export function setQty(slug, qty) {
  const it = cart.items.find((i) => i.slug === slug);
  if (!it) return;
  if (qty <= 0) cart.items = cart.items.filter((i) => i.slug !== slug);
  else it.qty = Math.min(qty, it.stock ?? 99);
  persist();
}

export function removeItem(slug) { setQty(slug, 0); }
export function setCoupon(c) { cart.coupon = c || ""; persist(); }
export function clearCart() { cart.items = []; cart.coupon = ""; persist(); }

/** Payload for POST /cart/quote and /orders. */
export function payloadItems() {
  return cart.items.map((i) => ({ product_id: i.product_id, slug: i.slug, qty: i.qty }));
}
