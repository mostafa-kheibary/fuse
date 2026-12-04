<script>
  import { onMount } from "svelte";
  import Layout from "../components/Layout.svelte";
  import Seo from "../components/Seo.svelte";
  import { cart, loadCart, setQty, removeItem, setCoupon, payloadItems } from "../lib/cart.svelte.js";
  import { api, money, qs } from "../lib/shop.js";

  let quote = $state(null);
  let busy = $state(false);
  let error = $state("");
  let couponInput = $state("");
  let seq = 0;

  async function refresh() {
    if (!cart.items.length) { quote = null; return; }
    const my = ++seq;
    busy = true; error = "";
    try {
      const q = await api("/cart/quote", { method: "POST", body: { items: payloadItems(), coupon: cart.coupon || undefined } });
      if (my === seq) quote = q;
    } catch (e) {
      if (my === seq) error = e.message;
    } finally {
      if (my === seq) busy = false;
    }
  }
  onMount(() => { loadCart(); couponInput = cart.coupon; refresh(); });

  function change(slug, qty) { setQty(slug, qty); refresh(); }
  function remove(slug) { removeItem(slug); refresh(); }
  function applyCoupon(e) { e.preventDefault(); setCoupon(couponInput.trim()); refresh(); }
  function dropCoupon() { setCoupon(""); couponInput = ""; refresh(); }

  const line = (slug) => quote?.lines?.find((l) => l.slug === slug);
  const issues = $derived((quote?.lines || []).filter((l) => l.ok === false && l.issue));
  const couponBad = $derived(quote?.coupon && quote.coupon.valid === false);
</script>

<Seo title="Cart" noindex />
<Layout>
  <div class="page-head"><h1>Your cart</h1></div>
  {#if !cart.ready}
    <p class="muted">Loading your cart…</p>
  {:else if cart.items.length === 0}
    <div class="empty-state"><p>Your cart is empty.</p><a class="btn primary" href="/shop">Continue shopping</a></div>
  {:else}
    <div class="cart-grid">
      <div class="cart-items">
        {#each cart.items as it (it.slug)}
          {@const l = line(it.slug)}
          <div class="cart-row">
            <a class="thumb" href={"/product/" + it.slug}>{#if (l?.image || it.image)}<img src={l?.image || it.image} alt="" />{/if}</a>
            <div class="grow">
              <a class="card-title" href={"/product/" + it.slug}>{l?.title || it.title}</a>
              <div class="muted small">{money(l?.unit_price ?? it.price)} each</div>
              {#if l && l.ok === false && l.issue}<div class="err small">{l.issue}</div>{/if}
              <button class="link small" type="button" onclick={() => remove(it.slug)}>Remove</button>
            </div>
            <div class="qty">
              <button type="button" aria-label="Decrease" onclick={() => change(it.slug, it.qty - 1)}>&minus;</button>
              <input type="number" min="1" value={it.qty} aria-label="Quantity" onchange={(e) => change(it.slug, parseInt(e.currentTarget.value, 10) || 1)} />
              <button type="button" aria-label="Increase" onclick={() => change(it.slug, it.qty + 1)}>+</button>
            </div>
            <div class="line-total">{money(l ? l.line_total : it.price * it.qty)}</div>
          </div>
        {/each}
      </div>

      <aside class="summary" class:busy>
        <h2>Order summary</h2>
        <form class="coupon" onsubmit={applyCoupon}>
          <input type="text" bind:value={couponInput} placeholder="Coupon code" aria-label="Coupon code" />
          <button class="btn small" type="submit">Apply</button>
        </form>
        {#if quote?.coupon}
          {#if couponBad}<div class="err small">{quote.coupon.message || "Invalid coupon"}</div>
          {:else}<div class="ok-text small">Coupon {quote.coupon.code} applied <button class="link" type="button" onclick={dropCoupon}>remove</button></div>{/if}
        {/if}
        {#if error}<div class="err small">{error}</div>{/if}
        <dl class="totals">
          <div><dt>Subtotal</dt><dd>{quote ? money(quote.subtotal) : "…"}</dd></div>
          {#if quote && quote.discount > 0}<div><dt>Discount</dt><dd>&minus;{money(quote.discount)}</dd></div>{/if}
          <div><dt>Shipping</dt><dd>{quote ? (quote.shipping ? money(quote.shipping) : "Free") : "…"}</dd></div>
          <div><dt>Tax</dt><dd>{quote ? money(quote.tax) : "…"}</dd></div>
          <div class="grand"><dt>Total</dt><dd>{quote ? money(quote.total) : "…"}</dd></div>
        </dl>
        {#if issues.length}<div class="notice warn">Please fix the items marked above before checking out.</div>{/if}
        <a class="btn primary lg block" class:disabled={!quote || quote.ok === false} aria-disabled={!quote || quote.ok === false} href="/checkout">Checkout</a>
        <a class="center small" href="/shop">Continue shopping</a>
      </aside>
    </div>
  {/if}
</Layout>
