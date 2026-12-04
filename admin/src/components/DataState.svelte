<script lang="ts">
  import type { Snippet } from 'svelte';
  let { loading, error, missing = false, empty = false, emptyText = 'Nothing here yet.', onretry, children }:
    { loading: boolean; error: string; missing?: boolean; empty?: boolean; emptyText?: string; onretry?: () => void; children: Snippet } = $props();
</script>
{#if loading && !empty}
  <p class="text-sm text-slate-500">Loading…</p>
{:else if missing}
  <div class="card text-sm text-slate-600">This feature is not available on the server yet ({error}).</div>
{:else if error}
  <div class="card border-red-200 bg-red-50 text-sm text-red-800">{error} {#if onretry}<button class="underline" onclick={onretry}>Retry</button>{/if}</div>
{:else if empty}
  <div class="card text-sm text-slate-500">{emptyText}</div>
{:else}
  {@render children()}
{/if}
