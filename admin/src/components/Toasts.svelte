<script lang="ts">
  import { toasts } from '../lib/state.svelte';
</script>
<div class="fixed right-4 top-4 z-50 flex w-80 flex-col gap-2">
  {#each toasts.list as t (t.id)}
    <div class="rounded-md border px-3 py-2 text-sm shadow {t.kind === 'error' ? 'border-red-300 bg-red-50 text-red-800' : t.kind === 'success' ? 'border-green-300 bg-green-50 text-green-800' : 'border-slate-300 bg-white'}">{t.msg}</div>
  {/each}
</div>
