<script lang="ts">
  import type { Snippet } from 'svelte';
  let { title, sub = '', children }: { title: string; sub?: string; children?: Snippet } = $props();
</script>
<div class="mb-4 flex flex-wrap items-center justify-between gap-2">
  <div><h1 class="text-xl font-semibold">{title}</h1>{#if sub}<p class="text-sm text-slate-500">{sub}</p>{/if}</div>
  <div class="flex gap-2">{@render children?.()}</div>
</div>
