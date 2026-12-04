<script>
  import { cms } from "@cms/theme";
  import { onMount } from "svelte";
  import { cart, loadCart, count } from "../lib/cart.svelte.js";

  const name = cms.field("store.name", { label: "Store name", type: "text", default: "Storefront", group: "Store" }).value;
  const logo = cms.field("store.logo", { label: "Logo", type: "image", default: "", group: "Store" }).value;
  const nav = cms.field("nav.links", {
    label: "Navigation links", type: "repeater", group: "Navigation",
    default: [{ label: "Shop", url: "/shop" }, { label: "Blog", url: "/blog" }, { label: "Track order", url: "/order" }],
    fields: { label: { type: "text", label: "Label" }, url: { type: "text", label: "URL" } },
  }).value;
  const promoOn = cms.field("promo.enabled", { label: "Show promo banner", type: "boolean", default: true, group: "Promo banner" }).value;
  const promoText = cms.field("promo.text", { label: "Promo text", type: "text", default: "Free shipping on orders over $50", group: "Promo banner" }).value;
  const promoLink = cms.field("promo.link", { label: "Promo link", type: "text", default: "/shop", group: "Promo banner" }).value;

  let open = $state(false);
  onMount(loadCart);
  const n = $derived(cart.ready ? count() : 0);
</script>

{#if promoOn && promoText}
  <div class="promo">{#if promoLink}<a href={promoLink}>{promoText}</a>{:else}{promoText}{/if}</div>
{/if}
<header class="site-header">
  <div class="container bar">
    <a class="brand" href="/">
      {#if logo}<img src={logo} alt={name} />{:else}<span>{name}</span>{/if}
    </a>
    <button class="menu-btn" aria-label="Menu" aria-expanded={open} onclick={() => (open = !open)}>
      <span></span><span></span><span></span>
    </button>
    <nav class="nav" class:open>
      {#each nav as l}<a href={l.url}>{l.label}</a>{/each}
    </nav>
    <form class="search" action="/shop" method="get" role="search">
      <input type="search" name="q" placeholder="Search products" aria-label="Search products" />
    </form>
    <a class="cart-link" href="/cart" aria-label="Cart">
      <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M6 6h15l-1.6 9H7.6L6 3H3"/><circle cx="9" cy="20" r="1.5"/><circle cx="18" cy="20" r="1.5"/></svg>
      <span class="badge" class:zero={n === 0} data-testid="cart-count">{n}</span>
    </a>
  </div>
</header>
