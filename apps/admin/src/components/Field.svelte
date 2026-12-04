<script lang="ts">
  import type { Snippet } from 'svelte';
  // Label + control + hint + error. The control is rendered by the caller with the given id and describedby,
  // so native inputs keep their own semantics.
  let { label, hint = '', error = '', required = false, id = '', class: cls = '', children }: {
    label: string; hint?: string; error?: string; required?: boolean; id?: string; class?: string;
    children: Snippet<[{ id: string; describedby: string | undefined; invalid: boolean }]>;
  } = $props();
  const auto = 'f-' + Math.random().toString(36).slice(2, 9);
  const fid = $derived(id || auto);
  const describedby = $derived([hint && fid + '-h', error && fid + '-e'].filter(Boolean).join(' ') || undefined);
</script>
<div class={cls}>
  <label class="field-label" for={fid}>{label}{#if required}<span class="text-muted font-normal">{' '}(required)</span>{/if}</label>
  {@render children({ id: fid, describedby, invalid: !!error })}
  {#if hint}<p id={fid + '-h'} class="field-hint">{hint}</p>{/if}
  {#if error}<p id={fid + '-e'} class="field-error">{error}</p>{/if}
</div>
