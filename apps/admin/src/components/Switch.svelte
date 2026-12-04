<script lang="ts">
  // A native checkbox exposed as a switch (role="switch"), for on/off settings that apply when saved.
  let { checked = $bindable(false), label, hint = '', disabled = false, onchange }: {
    checked?: boolean; label: string; hint?: string; disabled?: boolean; onchange?: (v: boolean) => void;
  } = $props();
  const id = 'sw-' + Math.random().toString(36).slice(2, 9);
</script>
<div class="flex items-start gap-3">
  <input {id} type="checkbox" role="switch" class="switch mt-0.5" bind:checked {disabled} aria-describedby={hint ? id + '-h' : undefined} onchange={() => onchange?.(checked)} />
  <div class="min-w-0">
    <label for={id} class="font-medium">{label}</label>
    {#if hint}<p id={id + '-h'} class="meta">{hint}</p>{/if}
  </div>
</div>
<style>
  .switch {
    appearance: none; position: relative; width: 36px; height: 20px; flex: none;
    border: 1px solid transparent; border-radius: 999px; background: var(--edge);
    transition: background-color 120ms, border-color 120ms;
  }
  .switch::after {
    content: ''; position: absolute; top: 2px; left: 2px; width: 14px; height: 14px; border-radius: 999px;
    background: #fff; box-shadow: 0 1px 2px rgb(0 0 0 / 0.2); transition: transform 120ms, background-color 120ms;
  }
  .switch:checked { background: var(--accent); border-color: var(--accent); }
  .switch:checked::after { transform: translateX(16px); background: var(--on-accent); }
  .switch:focus-visible { outline: 2px solid var(--ink); outline-offset: 2px; }
  .switch:disabled { opacity: 0.55; }
  @media (pointer: coarse) { .switch { margin-block: 12px; } }
</style>
