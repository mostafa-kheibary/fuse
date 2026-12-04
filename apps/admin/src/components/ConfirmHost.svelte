<script lang="ts">
  import { confirmState } from '../lib/state.svelte';
  import Dialog from './Dialog.svelte';
  // Renders the single app-wide confirmation dialog requested through ask() / confirmAction().
  let checked = $state(false);
  let busy = $state(false);
  function done(ok: boolean) {
    const r = confirmState.resolve;
    const c = checked;
    confirmState.open = null; confirmState.resolve = null; checked = false; busy = false;
    r?.({ ok, checked: c });
  }
</script>
{#if confirmState.open}
  {@const o = confirmState.open}
  <Dialog title={o.title} size="sm" onclose={() => done(false)}>
    {#if o.body}<p>{o.body}</p>{/if}
    {#if o.check}
      <label class="mt-4 flex items-start gap-2"><input type="checkbox" class="mt-0.5" bind:checked />{o.check}</label>
    {/if}
    {#snippet footer()}
      <button type="button" class="btn" onclick={() => done(false)}>{o.cancel ?? 'Cancel'}</button>
      <button type="button" class="btn {o.danger ? 'btn-danger' : 'btn-primary'}" disabled={busy} onclick={() => { busy = true; done(true); }}>{o.confirm}</button>
    {/snippet}
  </Dialog>
{/if}
