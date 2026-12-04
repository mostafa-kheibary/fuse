<script>
  import { qs } from "../lib/shop.js";
  let { base, query = {}, page = 1, pages = 1 } = $props();
  const href = (p) => base + qs({ ...query, page: p > 1 ? p : undefined });
</script>

{#if pages > 1}
  <nav class="pager" aria-label="Pagination">
    {#if page > 1}<a href={href(page - 1)} rel="prev">&larr; Prev</a>{/if}
    {#each Array.from({ length: pages }, (_, i) => i + 1) as p}
      {#if p === page}<span class="cur" aria-current="page">{p}</span>{:else}<a href={href(p)}>{p}</a>{/if}
    {/each}
    {#if page < pages}<a href={href(page + 1)} rel="next">Next &rarr;</a>{/if}
  </nav>
{/if}
