<script lang="ts">
  import { api } from '../lib/api';
  import { errMsg, notify } from '../lib/state.svelte';
  import Dialog from './Dialog.svelte';
  import Field from './Field.svelte';
  let { onclose }: { onclose: () => void } = $props();
  let current = $state(''); let next = $state(''); let again = $state('');
  let error = $state(''); let busy = $state(false);
  const mismatch = $derived(again.length > 0 && next !== again);
  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (mismatch) return;
    busy = true; error = '';
    try { await api.auth.changePassword(current, next); notify('success', 'Password changed'); onclose(); }
    catch (err) { error = errMsg(err); } finally { busy = false; }
  }
</script>
<Dialog title="Change password" size="sm" dismissable={false} {onclose}>
  <form id="pw-form" class="space-y-4" onsubmit={submit}>
    <Field label="Current password">{#snippet children({ id })}<input {id} class="control" type="password" autocomplete="current-password" required bind:value={current} />{/snippet}</Field>
    <Field label="New password" hint="Use at least 8 characters.">{#snippet children({ id, describedby })}<input {id} aria-describedby={describedby} class="control" type="password" autocomplete="new-password" minlength="8" required bind:value={next} />{/snippet}</Field>
    <Field label="Repeat new password" error={mismatch ? 'The two new passwords do not match.' : ''}>{#snippet children({ id, describedby, invalid })}<input {id} aria-describedby={describedby} aria-invalid={invalid} class="control" type="password" autocomplete="new-password" required bind:value={again} />{/snippet}</Field>
    {#if error}<p class="field-error" role="alert">{error}</p>{/if}
  </form>
  {#snippet footer()}
    <button type="button" class="btn" onclick={onclose}>Cancel</button>
    <button type="submit" form="pw-form" class="btn btn-primary" disabled={busy || mismatch}>{busy ? 'Changing password' : 'Change password'}</button>
  {/snippet}
</Dialog>
