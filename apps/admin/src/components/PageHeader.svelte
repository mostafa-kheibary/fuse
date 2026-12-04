<script lang="ts">
  import type { Snippet } from 'svelte';
  import { setTitle } from '../lib/state.svelte';
  import Icon from './Icon.svelte';
  // Page title block: a large bold title with a muted description, actions aligned to the right.
  let { title, description = '', back, docTitle, meta, children }: {
    title: string; description?: string; back?: { href: string; label: string }; docTitle?: string; meta?: Snippet; children?: Snippet;
  } = $props();
  $effect(() => setTitle(docTitle ?? title));
</script>
<header class="mb-8">
  {#if back}<a href={back.href} class="mb-3 -ml-1 inline-flex min-h-8 items-center gap-1 rounded-md px-1 text-dense text-muted no-underline hover:text-ink"><Icon name="chevron" size={14} class="rotate-180" />{back.label}</a>{/if}
  <div class="flex flex-wrap items-end justify-between gap-x-6 gap-y-4">
    <div class="min-w-0">
      <h1 class="text-title font-bold tracking-[-0.025em] break-words">{title}</h1>
      {#if description}<p class="mt-1.5 max-w-[70ch] text-[15px] text-muted">{description}</p>{/if}
      {@render meta?.()}
    </div>
    {#if children}<div class="flex flex-wrap items-center gap-2">{@render children()}</div>{/if}
  </div>
</header>
