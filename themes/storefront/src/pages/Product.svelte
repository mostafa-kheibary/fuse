<script>
  import { cms } from "@cms/theme";
  import Layout from "../components/Layout.svelte";
  import Seo from "../components/Seo.svelte";
  import { remote } from "../lib/remote.svelte.js";
  import { addItem, setQty, cart, loadCart } from "../lib/cart.svelte.js";
  import { money, inStock, categoryName, categorySlug, currency } from "../lib/shop.js";
  import { onMount } from "svelte";

  let { params = {} } = $props();
  const res = remote("shop.product", { slug: params.slug });
  const p = $derived(res.data && res.data.slug ? res.data : null);
  const imgs = $derived(p && Array.isArray(p.images) ? p.images.map((x) => (typeof x === "string" ? x : x.url || x.src)).filter(Boolean) : []);
  let sel = $state(0);
  let qty = $state(1);
  let added = $state(false);
  const sale = $derived(p && p.compare_at_price && p.compare_at_price > p.price);
  const stockMsg = $derived(!p ? "" : !inStock(p) ? "Out of stock" : p.stock !== null && p.stock !== undefined && p.stock <= 5 ? `Only ${p.stock} left` : "In stock");
  const max = $derived(p && p.stock !== null && p.stock !== undefined ? Math.max(1, p.stock) : 99);
  const origin = cms.request().origin || cms.site()["site.url"] || "";
  const jsonld = $derived(
    p ? {
      "@context": "https://schema.org", "@type": "Product", name: p.title, description: (p.description || "").replace(/<[^>]+>/g, "").slice(0, 500),
      image: imgs, sku: p.sku || p.slug,
      offers: { "@type": "Offer", priceCurrency: currency(), price: (p.price / 100).toFixed(2), availability: inStock(p) ? "https://schema.org/InStock" : "https://schema.org/OutOfStock", url: origin + "/product/" + p.slug },
    } : null
  );
  onMount(loadCart);
  function add() {
    addItem(p, qty);
    added = true;
    setTimeout(() => (added = false), 2500);
  }
  const inCart = $derived(p ? cart.items.find((i) => i.slug === p.slug)?.qty || 0 : 0);
</script>

<Seo title={p ? p.title : "Product"} description={p ? (p.description || "").replace(/<[^>]+>/g, "").slice(0, 160) : ""} image={imgs[0] || ""} type="product" {jsonld} />
<Layout>
  {#if res.loading}
    <div class="product"><div class="gallery"><div class="skel big"></div></div><div class="info"><div class="line"></div><div class="line short"></div></div></div>
  {:else if !p}
    <div class="empty-state"><h1>Product not found</h1><p class="muted">This product may no longer be available.</p><a class="btn primary" href="/shop">Back to shop</a></div>
  {:else}
    <nav class="crumbs"><a href="/">Home</a> / <a href="/shop">Shop</a>{#if p.category} / <a href={"/category/" + categorySlug(p.category)}>{categoryName(p.category)}</a>{/if}</nav>
    <div class="product">
      <div class="gallery">
        <div class="main-img">{#if imgs[sel]}<img src={imgs[sel]} alt={p.title} />{:else}<div class="noimg">No image</div>{/if}</div>
        {#if imgs.length > 1}
          <div class="thumbs">
            {#each imgs as u, i}
              <button type="button" class:active={i === sel} aria-label={"Image " + (i + 1)} onclick={() => (sel = i)}><img src={u} alt="" /></button>
            {/each}
          </div>
        {/if}
      </div>
      <div class="info">
        {#if p.category}<div class="eyebrow">{categoryName(p.category)}</div>{/if}
        <h1>{p.title}</h1>
        <div class="price lg">
          <span class="now">{money(p.price)}</span>
          {#if sale}<s class="was">{money(p.compare_at_price)}</s><span class="tag sale inline">Save {Math.round((1 - p.price / p.compare_at_price) * 100)}%</span>{/if}
        </div>
        <div class="stock" class:out={!inStock(p)} class:low={inStock(p) && stockMsg.startsWith("Only")}>{stockMsg}</div>
        {#if p.description}<div class="desc">{@html p.description}</div>{/if}
        <div class="buy">
          <div class="qty">
            <button type="button" aria-label="Decrease" onclick={() => (qty = Math.max(1, qty - 1))} disabled={!inStock(p)}>&minus;</button>
            <input type="number" min="1" {max} bind:value={qty} aria-label="Quantity" disabled={!inStock(p)} />
            <button type="button" aria-label="Increase" onclick={() => (qty = Math.min(max, qty + 1))} disabled={!inStock(p)}>+</button>
          </div>
          <button class="btn primary lg grow" type="button" onclick={add} disabled={!inStock(p)}>{inStock(p) ? "Add to cart" : "Sold out"}</button>
        </div>
        {#if added}<div class="notice ok" role="status">Added to cart. <a href="/cart">View cart</a></div>{/if}
        {#if inCart && !added}<div class="muted small">{inCart} in your cart</div>{/if}
      </div>
    </div>
  {/if}
</Layout>
