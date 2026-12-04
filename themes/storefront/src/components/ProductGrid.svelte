<script>
  import ProductCard from "./ProductCard.svelte";
  let { items = [], loading = false, empty = "No products found." } = $props();
</script>

{#if loading}
  <div class="grid">{#each [1, 2, 3, 4] as _}<div class="card skel"><div class="card-img"></div><div class="card-body"><div class="line"></div><div class="line short"></div></div></div>{/each}</div>
{:else if items.length === 0}
  <p class="empty">{empty}</p>
{:else}
  <div class="grid">{#each items as p (p.slug)}<ProductCard product={p} />{/each}</div>
{/if}
