<script lang="ts">
  import { toasts, dismiss } from '../lib/state.svelte';
  import Icon from './Icon.svelte';
  // Two live regions so errors interrupt (assertive) and confirmations do not (polite).
</script>
<div class="pointer-events-none fixed inset-x-3 bottom-3 z-[60] flex flex-col items-end gap-2 sm:inset-x-auto sm:right-5 sm:bottom-5 sm:w-[380px]">
  <div class="flex w-full flex-col gap-2 empty:hidden" aria-live="polite" role="status">
    {#each toasts.list.filter((t) => t.kind !== 'error') as t (t.id)}
      <div class="pointer-events-auto flex w-full items-start gap-2 rounded-xl border border-rule bg-sheet px-4 py-3 shadow-float">
        {#if t.kind === 'success'}<Icon name="check" class="mt-[3px] text-success" />{/if}
        <p class="min-w-0 flex-1 break-words">{t.msg}</p>
        <button type="button" class="btn btn-quiet btn-sm -my-1 -mr-1 h-8 w-8 !px-0" aria-label="Dismiss message" onclick={() => dismiss(t.id)}><Icon name="close" size={14} /></button>
      </div>
    {/each}
  </div>
  <div class="flex w-full flex-col gap-2 empty:hidden" aria-live="assertive" role="alert">
    {#each toasts.list.filter((t) => t.kind === 'error') as t (t.id)}
      <div class="pointer-events-auto flex w-full items-start gap-2 rounded-xl border border-danger/40 bg-sheet px-4 py-3 shadow-float">
        <Icon name="alert" class="mt-[3px] text-danger" />
        <p class="min-w-0 flex-1 break-words"><span class="font-semibold text-danger">Error: </span>{t.msg}</p>
        <button type="button" class="btn btn-quiet btn-sm -my-1 -mr-1 h-8 w-8 !px-0" aria-label="Dismiss error" onclick={() => dismiss(t.id)}><Icon name="close" size={14} /></button>
      </div>
    {/each}
  </div>
</div>
