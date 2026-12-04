<script lang="ts">
  import { fieldList, type FieldDef, type MediaItem } from '../lib/api';
  import MediaPicker from './MediaPicker.svelte';
  import FieldInput from './FieldInput.svelte';
  import Field from './Field.svelte';
  import Switch from './Switch.svelte';

  // Renders one typed field (content type field or theme field) with its label, hint and control.
  let { def, value = $bindable(), depth = 0 }: { def: FieldDef; value: any; depth?: number } = $props();
  let picker = $state(false);
  const t = $derived((def.type || 'text').toLowerCase().replace(/[- ]/g, '_'));
  const label = $derived(def.label || humanize(def.name));
  const hint = $derived(def.help || def.description || (t === 'richtext' || t === 'rich_text' ? 'HTML is allowed.' : t === 'markdown' ? 'Markdown is allowed.' : ''));
  const subfields = $derived(fieldList(def.fields as any));
  const opts = $derived((def.options || (def as any).choices || []).map((o: any) => (typeof o === 'object' ? o : { value: o, label: String(o) })));
  const isMedia = $derived(t === 'image' || t === 'media' || t === 'video' || t === 'file');

  function humanize(s: string) { const x = String(s).split('.').pop()!.replace(/[_-]+/g, ' '); return x.charAt(0).toUpperCase() + x.slice(1); }
  function blank(fields: FieldDef[]) {
    const o: Record<string, any> = {};
    for (const f of fields) o[f.name] = f.default ?? (f.type === 'boolean' ? false : f.type === 'repeater' ? [] : f.type === 'object' ? {} : '');
    return o;
  }
  function addRow() { value = [...(Array.isArray(value) ? value : []), blank(subfields)]; }
  function rmRow(i: number) { value = (value as any[]).filter((_, j) => j !== i); }
  function move(i: number, d: number) {
    const a = [...(value as any[])]; const j = i + d; if (j < 0 || j >= a.length) return;
    [a[i], a[j]] = [a[j], a[i]]; value = a;
  }
  function toggleMulti(v: any) {
    const a: any[] = Array.isArray(value) ? value : [];
    value = a.includes(v) ? a.filter((x) => x !== v) : [...a, v];
  }
  const isImageUrl = (u: string) => /\.(png|jpe?g|gif|webp|avif|svg)(\?|$)/i.test(u);
  $effect(() => { if (t === 'object' && (value === undefined || value === null || typeof value !== 'object')) value = {}; });
  $effect(() => { if (t === 'repeater' && !Array.isArray(value)) value = []; });
</script>

{#if t === 'boolean' || t === 'bool' || t === 'checkbox'}
  <Switch {label} {hint} checked={!!value} onchange={(v) => (value = v)} />
{:else if t === 'object' || t === 'repeater' || t === 'multiselect' || t === 'multi_select'}
  <fieldset class="min-w-0">
    <legend class="field-label">{label}{#if def.required}<span class="font-normal text-muted">{' '}(required)</span>{/if}</legend>
    {#if hint}<p class="field-hint -mt-1 mb-2">{hint}</p>{/if}
    {#if t === 'object'}
      <div class="space-y-4 border-l border-rule pl-4">
        {#each subfields as f (f.name)}
          {#if value && typeof value === 'object'}<FieldInput def={f} bind:value={value[f.name]} depth={depth + 1} />{/if}
        {/each}
      </div>
    {:else if t === 'repeater'}
      <ol class="space-y-3">
        {#each Array.isArray(value) ? value : [] as _row, i (i)}
          <li class="border-t border-rule pt-3">
            <div class="mb-3 flex flex-wrap items-center justify-between gap-2">
              <span class="label-sm">Item {i + 1}</span>
              <span class="flex gap-1">
                <button type="button" class="btn btn-quiet btn-sm" disabled={i === 0} onclick={() => move(i, -1)} aria-label="Move item {i + 1} up">Move up</button>
                <button type="button" class="btn btn-quiet btn-sm" disabled={i === value.length - 1} onclick={() => move(i, 1)} aria-label="Move item {i + 1} down">Move down</button>
                <button type="button" class="btn btn-quiet btn-sm is-danger" onclick={() => rmRow(i)} aria-label="Remove item {i + 1}">Remove</button>
              </span>
            </div>
            <div class="space-y-4 border-l border-rule pl-4">
              {#each subfields as f (f.name)}<FieldInput def={f} bind:value={value[i][f.name]} depth={depth + 1} />{/each}
            </div>
          </li>
        {/each}
      </ol>
      <button type="button" class="btn btn-sm mt-3" onclick={addRow}>Add {label.toLowerCase()} item</button>
    {:else}
      <div class="flex flex-wrap gap-x-5 gap-y-2">
        {#each opts as o}
          <label class="inline-flex min-h-8 items-center gap-2"><input type="checkbox" checked={Array.isArray(value) && value.includes(o.value)} onchange={() => toggleMulti(o.value)} />{o.label ?? o.value}</label>
        {/each}
      </div>
    {/if}
  </fieldset>
{:else}
  <Field {label} {hint} required={!!def.required}>
    {#snippet children({ id, describedby })}
      {#if t === 'textarea' || t === 'richtext' || t === 'rich_text' || t === 'markdown'}
        <textarea {id} aria-describedby={describedby} class="control {t !== 'textarea' ? 'font-mono !text-[14px]' : ''}" rows={t === 'textarea' ? 3 : 10} bind:value></textarea>
      {:else if t === 'number' || t === 'integer' || t === 'float'}
        <input {id} aria-describedby={describedby} class="control max-w-[220px]" type="number" step={t === 'integer' ? 1 : 'any'} bind:value={() => value ?? '', (v: any) => (value = v === '' || v === null || v === undefined || Number.isNaN(v) ? null : Number(v))} />
      {:else if t === 'color'}
        <div class="flex max-w-[320px] gap-2">
          <input type="color" aria-label="{label}: pick a colour" value={value || '#000000'} oninput={(e) => (value = (e.target as HTMLInputElement).value)} class="h-[38px] w-12 rounded-lg border border-edge bg-sheet p-1" />
          <input {id} aria-describedby={describedby} class="control mono" bind:value placeholder="#RRGGBB" />
        </div>
      {:else if isMedia}
        <div class="flex flex-wrap items-center gap-2">
          {#if value && (t === 'image' || isImageUrl(String(value)))}
            <img src={value} alt="" width="48" height="48" class="h-12 w-12 rounded-lg border border-rule object-cover" />
          {/if}
          <input {id} aria-describedby={describedby} class="control min-w-0 flex-1 basis-56" placeholder="/media/file.jpg or https://" bind:value />
          <button type="button" class="btn" onclick={() => (picker = true)}>Choose from library</button>
          {#if value}<button type="button" class="btn btn-quiet" onclick={() => (value = '')}>Clear</button>{/if}
        </div>
        {#if picker}<MediaPicker kind={t === 'image' ? 'image/' : t === 'video' ? 'video/' : ''} onclose={() => (picker = false)} onselect={(m: MediaItem) => (value = m.url)} />{/if}
      {:else if t === 'url'}
        <input {id} aria-describedby={describedby} class="control" type="url" placeholder="https://" bind:value />
      {:else if t === 'email'}
        <input {id} aria-describedby={describedby} class="control" type="email" bind:value />
      {:else if t === 'date'}
        <input {id} aria-describedby={describedby} class="control max-w-[220px]" type="date" bind:value />
      {:else if t === 'datetime'}
        <input {id} aria-describedby={describedby} class="control max-w-[260px]" type="datetime-local" bind:value />
      {:else if t === 'select'}
        <select {id} aria-describedby={describedby} class="control max-w-[360px]" bind:value>
          <option value="">Not set</option>
          {#each opts as o}<option value={o.value}>{o.label ?? o.value}</option>{/each}
        </select>
      {:else if t === 'json'}
        <textarea {id} aria-describedby={describedby} class="control font-mono !text-[14px]" rows="6" value={typeof value === 'string' ? value : JSON.stringify(value ?? null, null, 2)} oninput={(e) => { const s = (e.target as HTMLTextAreaElement).value; try { value = JSON.parse(s); } catch { value = s; } }}></textarea>
      {:else}
        <input {id} aria-describedby={describedby} class="control" type="text" bind:value />
      {/if}
    {/snippet}
  </Field>
{/if}
