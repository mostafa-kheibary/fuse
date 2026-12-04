<script lang="ts">
  import type { Snippet } from 'svelte';
  import { onMount } from 'svelte';
  import Icon from './Icon.svelte';
  // Native modal <dialog>: the browser traps focus and makes the page inert; Escape fires `cancel`.
  // Mount it to open, unmount to close. Focus returns to the control that opened it.
  let { title, onclose, size = 'md', dismissable = true, description = '', children, footer }: {
    title: string; onclose: () => void; size?: 'sm' | 'md' | 'lg'; dismissable?: boolean; description?: string;
    children: Snippet; footer?: Snippet;
  } = $props();
  let el: HTMLDialogElement;
  const uid = 'dlg-' + Math.random().toString(36).slice(2, 8);
  onMount(() => {
    const opener = document.activeElement as HTMLElement | null;
    el.showModal();
    return () => { if (el.open) el.close(); if (opener && document.contains(opener)) opener.focus(); };
  });
  function cancel(e: Event) { e.preventDefault(); onclose(); }
  function backdrop(e: MouseEvent) { if (dismissable && e.target === el) onclose(); }
  const width = { sm: 'max-w-[440px]', md: 'max-w-[600px]', lg: 'max-w-[880px]' };
</script>
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog bind:this={el} oncancel={cancel} onclick={backdrop} aria-labelledby={uid} aria-describedby={description ? uid + '-d' : undefined}
  class="m-auto w-[calc(100%-24px)] {width[size]} max-h-[min(90dvh,900px)] overflow-hidden rounded-xl border border-rule bg-sheet p-0 text-ink shadow-float backdrop:bg-black/40 backdrop:backdrop-blur-[2px]">
  <div class="flex max-h-[min(90dvh,900px)] flex-col">
    <div class="flex items-start justify-between gap-4 px-6 pt-5 pb-3">
      <div class="min-w-0">
        <h2 id={uid} class="text-[17px] font-semibold tracking-[-0.01em] break-words">{title}</h2>
        {#if description}<p id={uid + '-d'} class="mt-1 text-muted">{description}</p>{/if}
      </div>
      <button type="button" class="btn btn-quiet btn-icon -mt-1 -mr-2" aria-label="Close" onclick={onclose}><Icon name="close" /></button>
    </div>
    <div class="min-h-0 flex-1 overflow-y-auto px-6 py-3">{@render children()}</div>
    {#if footer}<div class="flex flex-wrap justify-end gap-2 px-6 pt-3 pb-5">{@render footer()}</div>{/if}
  </div>
</dialog>
<style>
  dialog[open] { animation: rise 120ms ease-out; }
  @keyframes rise { from { opacity: 0; transform: translateY(4px) scale(0.985); } to { opacity: 1; transform: none; } }
</style>
