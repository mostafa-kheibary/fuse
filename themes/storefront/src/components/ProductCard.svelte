<script>
  import { money, imgUrl, inStock, categoryName } from "../lib/shop.js";
  let { product } = $props();
  const p = $derived(product);
  const sale = $derived(p.compare_at_price && p.compare_at_price > p.price);
</script>

<a class="card" href={"/product/" + p.slug}>
  <div class="card-img">
    {#if imgUrl(p)}<img src={imgUrl(p)} alt={p.title} loading="lazy" />{:else}<div class="noimg">No image</div>{/if}
    {#if !inStock(p)}<span class="tag out">Sold out</span>{:else if sale}<span class="tag sale">Sale</span>{/if}
  </div>
  <div class="card-body">
    {#if p.category}<div class="eyebrow">{categoryName(p.category)}</div>{/if}
    <div class="card-title">{p.title}</div>
    <div class="price">
      <span class="now">{money(p.price)}</span>
      {#if sale}<s class="was">{money(p.compare_at_price)}</s>{/if}
    </div>
  </div>
</a>
