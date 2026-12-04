<script lang="ts">
  // Previous / next with the visible range. `total` is optional: some endpoints only say whether a page was full.
  let { page, size, count, total, onpage }: { page: number; size: number; count: number; total?: number; onpage: (p: number) => void } = $props();
  const from = $derived(count ? page * size + 1 : 0);
  const to = $derived(page * size + count);
  const hasNext = $derived(total !== undefined ? to < total : count === size);
</script>
{#if page > 0 || hasNext}
  <nav class="mt-4 flex flex-wrap items-center justify-between gap-3" aria-label="Pagination">
    <p class="meta">Showing {from} to {to}{#if total !== undefined} of {total}{/if}</p>
    <div class="flex gap-2">
      <button type="button" class="btn btn-sm" disabled={page === 0} onclick={() => onpage(page - 1)}>Previous page</button>
      <button type="button" class="btn btn-sm" disabled={!hasNext} onclick={() => onpage(page + 1)}>Next page</button>
    </div>
  </nav>
{/if}
