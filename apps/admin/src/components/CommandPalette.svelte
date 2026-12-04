<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { go } from '../lib/state.svelte';
  import Icon from './Icon.svelte';

  type Item = { href: string; title: string; icon?: string };
  let { groups, onclose }: { groups: { label: string; items: Item[] }[]; onclose: () => void } = $props();

  let el: HTMLDialogElement;
  let input = $state<HTMLInputElement>();
  let q = $state('');
  let active = $state(0);

  const results = $derived.by(() => {
    const needle = q.trim().toLowerCase();
    return groups
      .map((g) => ({ label: g.label, items: g.items.filter((i) => !needle || i.title.toLowerCase().includes(needle) || g.label.toLowerCase().includes(needle)) }))
      .filter((g) => g.items.length);
  });
  const flat = $derived(results.flatMap((g) => g.items));
  $effect(() => { void q; active = 0; });

  onMount(() => {
    const opener = document.activeElement as HTMLElement | null;
    el.showModal();
    tick().then(() => input?.focus());
    return () => { if (el.open) el.close(); if (opener && document.contains(opener)) opener.focus(); };
  });

  function pick(it: Item) { onclose(); go(it.href); }
  function onKey(e: KeyboardEvent) {
    if (e.key === 'ArrowDown') { e.preventDefault(); active = Math.min(active + 1, flat.length - 1); scrollActive(); }
    else if (e.key === 'ArrowUp') { e.preventDefault(); active = Math.max(active - 1, 0); scrollActive(); }
    else if (e.key === 'Enter' && flat[active]) { e.preventDefault(); pick(flat[active]); }
  }
  function scrollActive() { tick().then(() => el.querySelector('[data-active="true"]')?.scrollIntoView({ block: 'nearest' })); }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog bind:this={el} aria-label="Search pages" oncancel={(e) => { e.preventDefault(); onclose(); }} onclick={(e) => { if (e.target === el) onclose(); }}
  class="palette mx-auto mt-[12vh] w-[calc(100%-24px)] max-w-[560px] overflow-hidden rounded-xl border border-rule bg-sheet p-0 text-ink shadow-float backdrop:bg-black/40">
  <div class="flex items-center gap-2.5 border-b border-rule px-4">
    <Icon name="search" size={17} class="text-muted" />
    <input bind:this={input} bind:value={q} onkeydown={onKey} type="text" placeholder="Search pages" aria-label="Search pages"
      role="combobox" aria-expanded="true" aria-controls="palette-list" aria-activedescendant={flat[active] ? 'pal-' + active : undefined}
      class="h-12 min-w-0 flex-1 bg-transparent text-[15px] outline-none placeholder:text-muted" />
    <kbd class="kbd">Esc</kbd>
  </div>
  <div id="palette-list" role="listbox" aria-label="Pages" class="max-h-[min(60dvh,420px)] overflow-y-auto p-2">
    {#if !flat.length}
      <p class="px-3 py-8 text-center text-muted">No page matches “{q}”.</p>
    {/if}
    {#each results as g (g.label)}
      <p class="px-3 pt-2 pb-1 text-dense font-medium text-muted">{g.label}</p>
      {#each g.items as it (it.href)}
        {@const idx = flat.indexOf(it)}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <div id={'pal-' + idx} role="option" tabindex="-1" aria-selected={idx === active} data-active={idx === active}
          class="flex min-h-10 items-center gap-3 rounded-lg px-3 {idx === active ? 'bg-hover text-ink' : 'text-ink/85'}"
          onmousemove={() => (active = idx)} onclick={() => pick(it)}>
          <Icon name={it.icon ?? 'dot'} size={16} class="text-muted" /><span class="flex-1 truncate">{it.title}</span>
          {#if idx === active}<Icon name="arrow" size={14} class="text-muted" />{/if}
        </div>
      {/each}
    {/each}
  </div>
</dialog>

<style>
  .palette[open] { animation: pop 120ms ease-out; }
  @keyframes pop { from { opacity: 0; transform: scale(0.98); } to { opacity: 1; transform: none; } }
</style>
