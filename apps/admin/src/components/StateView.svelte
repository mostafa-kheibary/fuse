<script lang="ts">
  import type { Snippet } from 'svelte';
  import Icon from './Icon.svelte';
  // One component for loading, empty, error and permission states. Each says what happened and what to do next.
  let { kind, title, body = '', onretry, action, compact = false }: {
    kind: 'loading' | 'empty' | 'error' | 'forbidden'; title: string; body?: string; onretry?: () => void; action?: Snippet; compact?: boolean;
  } = $props();
</script>
<div class="{compact || kind === 'loading' ? 'py-4' : 'flex flex-col items-center rounded-xl border border-dashed border-rule px-6 py-14 text-center'}" role={kind === 'error' ? 'alert' : kind === 'loading' ? 'status' : undefined}>
  {#if kind === 'loading'}
    <p class="text-muted">{title}</p>
  {:else}
    <p class="flex items-start gap-2 font-semibold {compact ? '' : 'text-[15px]'} {kind === 'error' ? 'text-danger' : 'text-ink'}">
      {#if kind === 'error'}<Icon name="alert" class="mt-[3px]" />{/if}{title}
    </p>
    {#if body}<p class="mt-1 max-w-[60ch] text-muted">{body}</p>{/if}
    {#if onretry || action}
      <div class="mt-3 flex flex-wrap gap-2">
        {#if onretry}<button type="button" class="btn btn-sm" onclick={onretry}>Try again</button>{/if}
        {@render action?.()}
      </div>
    {/if}
  {/if}
</div>
