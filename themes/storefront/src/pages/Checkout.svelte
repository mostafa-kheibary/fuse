<script>
  import { onMount } from "svelte";
  import Layout from "../components/Layout.svelte";
  import Seo from "../components/Seo.svelte";
  import { cart, loadCart, payloadItems, clearCart } from "../lib/cart.svelte.js";
  import { api, money } from "../lib/shop.js";

  let quote = $state(null);
  let busy = $state(false);
  let error = $state("");
  let issues = $state([]);
  let f = $state({ name: "", email: "", phone: "", line1: "", line2: "", city: "", state: "", postal_code: "", country: "US", notes: "" });

  onMount(async () => {
    loadCart();
    try { Object.assign(f, JSON.parse(sessionStorage.getItem("fuse_checkout_form") || "{}")); } catch { /* ignore */ }
    if (!cart.items.length) return;
    try { quote = await api("/cart/quote", { method: "POST", body: { items: payloadItems(), coupon: cart.coupon || undefined } }); }
    catch (e) { error = e.message; }
  });

  async function submit(e) {
    e.preventDefault();
    busy = true; error = ""; issues = [];
    try {
      sessionStorage.setItem("fuse_checkout_form", JSON.stringify({ ...f, notes: "" }));
    } catch { /* ignore */ }
    try {
      const res = await api("/orders", {
        method: "POST",
        body: {
          items: payloadItems(), coupon: cart.coupon || undefined,
          email: f.email.trim(), name: f.name.trim(), notes: f.notes || undefined,
          address: { line1: f.line1, line2: f.line2, city: f.city, state: f.state, postal_code: f.postal_code, country: f.country, phone: f.phone },
        },
      });
      const number = res.number || res.order?.number;
      try { sessionStorage.setItem("fuse_last_order", JSON.stringify({ ...res, email: f.email.trim() })); } catch { /* ignore */ }
      clearCart();
      location.href = "/order/" + encodeURIComponent(number) + "?email=" + encodeURIComponent(f.email.trim()) + "&placed=1";
    } catch (err) {
      error = err.message;
      issues = Array.isArray(err.data?.issues) ? err.data.issues : [];
      busy = false;
      window.scrollTo({ top: 0, behavior: "smooth" });
    }
  }
</script>

<Seo title="Checkout" noindex />
<Layout>
  <div class="page-head"><h1>Checkout</h1></div>
  {#if cart.ready && cart.items.length === 0}
    <div class="empty-state"><p>Your cart is empty.</p><a class="btn primary" href="/shop">Continue shopping</a></div>
  {:else}
    <form class="cart-grid" onsubmit={submit}>
      <div class="form">
        {#if error}<div class="notice err-box" role="alert">{error}{#if issues.length}<ul>{#each issues as i}<li>{typeof i === "string" ? i : i.issue || JSON.stringify(i)}</li>{/each}</ul>{/if}</div>{/if}
        <h2>Contact</h2>
        <div class="row2">
          <label>Full name<input required bind:value={f.name} autocomplete="name" /></label>
          <label>Email<input required type="email" bind:value={f.email} autocomplete="email" /></label>
        </div>
        <label>Phone (optional)<input type="tel" bind:value={f.phone} autocomplete="tel" /></label>
        <h2>Shipping address</h2>
        <label>Address<input required bind:value={f.line1} autocomplete="address-line1" /></label>
        <label>Apartment, suite, etc. (optional)<input bind:value={f.line2} autocomplete="address-line2" /></label>
        <div class="row3">
          <label>City<input required bind:value={f.city} autocomplete="address-level2" /></label>
          <label>State / region<input bind:value={f.state} autocomplete="address-level1" /></label>
          <label>Postal code<input bind:value={f.postal_code} autocomplete="postal-code" /></label>
        </div>
        <label>Country<input bind:value={f.country} autocomplete="country" /></label>
        <label>Order notes (optional)<textarea rows="3" bind:value={f.notes}></textarea></label>
        <p class="muted small">Payment: pay on delivery. You will receive an order number to track your order.</p>
      </div>
      <aside class="summary">
        <h2>Your order</h2>
        {#each cart.items as it (it.slug)}
          <div class="mini"><span>{it.title} <span class="muted">&times; {it.qty}</span></span><span>{money(it.price * it.qty)}</span></div>
        {/each}
        {#if quote}
          <dl class="totals">
            <div><dt>Subtotal</dt><dd>{money(quote.subtotal)}</dd></div>
            {#if quote.discount > 0}<div><dt>Discount</dt><dd>&minus;{money(quote.discount)}</dd></div>{/if}
            <div><dt>Shipping</dt><dd>{quote.shipping ? money(quote.shipping) : "Free"}</dd></div>
            <div><dt>Tax</dt><dd>{money(quote.tax)}</dd></div>
            <div class="grand"><dt>Total</dt><dd>{money(quote.total)}</dd></div>
          </dl>
        {/if}
        <button class="btn primary lg block" type="submit" disabled={busy || !cart.items.length}>{busy ? "Placing order…" : "Place order"}</button>
        <a class="center small" href="/cart">Back to cart</a>
      </aside>
    </form>
  {/if}
</Layout>
