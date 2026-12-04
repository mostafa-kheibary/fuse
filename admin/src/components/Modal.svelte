<script lang="ts">
  import type { Snippet } from 'svelte';
  let { title, onclose, children, wide = false }: { title: string; onclose: () => void; children: Snippet; wide?: boolean } = $props();
</script>
<div class="fixed inset-0 z-40 flex items-start justify-center overflow-auto bg-black/40 p-6" role="presentation" onclick={(e) => { if (e.target === e.currentTarget) onclose(); }}>
  <div class="w-full rounded-lg bg-white shadow-xl {wide ? 'max-w-4xl' : 'max-w-lg'}">
    <div class="flex items-center justify-between border-b px-4 py-3">
      <h3 class="font-semibold">{title}</h3>
      <button class="text-slate-500 hover:text-slate-900" onclick={onclose} aria-label="Close">✕</button>
    </div>
    <div class="p-4">{@render children()}</div>
  </div>
</div>
