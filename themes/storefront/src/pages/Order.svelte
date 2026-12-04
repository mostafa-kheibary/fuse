<script>
  import { onMount } from "svelte";
  import Layout from "../components/Layout.svelte";
  import Seo from "../components/Seo.svelte";
  import { api, money } from "../lib/shop.js";

  let { params = {}, query = {} } = $props();
  let order = $state(null);
  let error = $state("");
  let loading = $state(true);
  let email = $state(query.email || "");
  const placed = query.placed === "1";

  async function load(e) {
    e?.preventDefault();
    if (!email) { loading = false; return; }
    loading = true; error = "";
    try { order = await api("/orders/" + encodeURIComponent(params.number) + "?email=" + encodeURIComponent(email)); }
    catch (err) { error = err.status === 404 ? "We could not find an order with that number and email." : err.message; order = null; }
    loading = false;
  }
  onMount(() => {
    if (!email) { try { const l = JSON.parse(sessionStorage.getItem("fuse_last_order") || "null"); if (l && (l.number === params.number)) email = l.email; } catch { /* ignore */ } }
    load();
  });
  const steps = ["pending", "paid", "shipped"];
</script>

<Seo title={"Order " + params.number} noindex />
<Layout>
  {#if loading}
    <p class="muted">Loading order…</p>
  {:else if !order}
    <div class="narrow">
      <h1>Order {params.number}</h1>
      {#if error}<div class="notice err-box">{error}</div>{/if}
      <form class="form" onsubmit={load}>
        <label>Email used for the order<input type="email" required bind:value={email} /></label>
        <button class="btn primary" type="submit">Find order</button>
      </form>
    </div>
  {:else}
    <div class="narrow">
      {#if placed}
        <div class="success">
          <div class="check">&#10003;</div>
          <h1>Thank you for your order!</h1>
          <p>Your order <strong>{order.number}</strong> has been received. Keep this number to track your order.</p>
        </div>
      {:else}
        <h1>Order {order.number}</h1>
      {/if}
      <div class="status-row">
        {#if order.status === "cancelled"}<span class="status cancelled">Cancelled</span>
        {:else}{#each steps as s, i}<span class="status" class:done={steps.indexOf(order.status) >= i}>{s}</span>{/each}{/if}
      </div>
      <div class="summary flat">
        {#each order.items || [] as it}
          <div class="mini"><span><a href={"/product/" + it.slug}>{it.title}</a> <span class="muted">&times; {it.qty}</span></span><span>{money(it.line_total, order.currency)}</span></div>
        {/each}
        <dl class="totals">
          <div><dt>Subtotal</dt><dd>{money(order.subtotal, order.currency)}</dd></div>
          {#if order.discount > 0}<div><dt>Discount{order.coupon_code ? " (" + order.coupon_code + ")" : ""}</dt><dd>&minus;{money(order.discount, order.currency)}</dd></div>{/if}
          <div><dt>Shipping</dt><dd>{order.shipping ? money(order.shipping, order.currency) : "Free"}</dd></div>
          <div><dt>Tax</dt><dd>{money(order.tax, order.currency)}</dd></div>
          <div class="grand"><dt>Total</dt><dd>{money(order.total, order.currency)}</dd></div>
        </dl>
      </div>
      {#if order.address}
        <h2>Shipping to</h2>
        <address>{order.name}<br />{order.address.line1}{#if order.address.line2}, {order.address.line2}{/if}<br />{order.address.city}{#if order.address.state}, {order.address.state}{/if} {order.address.postal_code}<br />{order.address.country}</address>
      {/if}
      <p><a class="btn" href="/shop">Continue shopping</a></p>
    </div>
  {/if}
</Layout>
