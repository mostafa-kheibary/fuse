<script lang="ts">
  import { fieldList, type FieldDef } from '../lib/api';
  import MediaPicker from './MediaPicker.svelte';
  import FieldInput from './FieldInput.svelte';

  let { def, value = $bindable(), depth = 0 }: { def: FieldDef; value: any; depth?: number } = $props();
  let picker = $state(false);
  const t = $derived((def.type || 'text').toLowerCase().replace(/[- ]/g, '_'));
  const subfields = $derived(fieldList(def.fields as any));
  const opts = $derived((def.options || (def as any).choices || []).map((o: any) => (typeof o === 'object' ? o : { value: o, label: String(o) })));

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
  $effect(() => { if (t === 'object' && (value === undefined || value === null || typeof value !== 'object')) value = {}; });
  $effect(() => { if (t === 'repeater' && !Array.isArray(value)) value = []; });
</script>

{#if t === 'textarea' || t === 'richtext' || t === 'rich_text' || t === 'markdown'}
  <textarea class="input {t !== 'textarea' ? 'font-mono' : ''}" rows={t === 'textarea' ? 3 : 8} bind:value></textarea>
  {#if t.startsWith('rich')}<p class="mt-0.5 text-xs text-slate-400">HTML allowed</p>{/if}
{:else if t === 'number' || t === 'integer' || t === 'float'}
  <input class="input" type="number" bind:value />
{:else if t === 'boolean' || t === 'bool' || t === 'checkbox'}
  <label class="inline-flex items-center gap-2 text-sm"><input type="checkbox" checked={!!value} onchange={(e) => (value = (e.target as HTMLInputElement).checked)} /> {def.label || def.name}</label>
{:else if t === 'color'}
  <div class="flex gap-2"><input type="color" value={value || '#000000'} oninput={(e) => (value = (e.target as HTMLInputElement).value)} class="h-8 w-12" /><input class="input" bind:value /></div>
{:else if t === 'image' || t === 'video' || t === 'file'}
  <div class="flex items-center gap-2">
    {#if value && t === 'image'}<img src={value} alt="" class="h-12 w-12 rounded border object-cover" />{/if}
    <input class="input" placeholder="URL" bind:value />
    <button type="button" class="btn" onclick={() => (picker = true)}>Choose</button>
    {#if value}<button type="button" class="btn" onclick={() => (value = '')}>✕</button>{/if}
  </div>
  {#if picker}<MediaPicker kind={t === 'file' ? '' : t} onclose={() => (picker = false)} onselect={(m) => (value = m.url || '/media/' + m.id)} />{/if}
{:else if t === 'url'}
  <input class="input" type="url" placeholder="https://" bind:value />
{:else if t === 'email'}
  <input class="input" type="email" bind:value />
{:else if t === 'date'}
  <input class="input" type="date" bind:value />
{:else if t === 'datetime'}
  <input class="input" type="datetime-local" bind:value />
{:else if t === 'select'}
  <select class="input" bind:value><option value="">—</option>{#each opts as o}<option value={o.value}>{o.label ?? o.value}</option>{/each}</select>
{:else if t === 'multiselect' || t === 'multi_select'}
  <div class="flex flex-wrap gap-2">{#each opts as o}
    <label class="inline-flex items-center gap-1 rounded border px-2 py-1 text-sm"><input type="checkbox" checked={Array.isArray(value) && value.includes(o.value)} onchange={() => toggleMulti(o.value)} />{o.label ?? o.value}</label>
  {/each}</div>
{:else if t === 'object'}
  <div class="space-y-3 rounded border border-slate-200 bg-slate-50 p-3">
    {#each subfields as f (f.name)}
      <div><span class="label">{f.label || f.name}</span>{#if value && typeof value === 'object'}<FieldInput def={f} bind:value={value[f.name]} depth={depth + 1} />{/if}</div>
    {/each}
  </div>
{:else if t === 'repeater'}
  <div class="space-y-2">
    {#each Array.isArray(value) ? value : [] as _row, i (i)}
      <div class="rounded border border-slate-200 bg-slate-50 p-3">
        <div class="mb-2 flex items-center justify-between text-xs text-slate-500">
          <span>Item {i + 1}</span>
          <span class="flex gap-1"><button type="button" class="btn !px-2 !py-0.5" onclick={() => move(i, -1)}>↑</button><button type="button" class="btn !px-2 !py-0.5" onclick={() => move(i, 1)}>↓</button><button type="button" class="btn !px-2 !py-0.5" onclick={() => rmRow(i)}>Remove</button></span>
        </div>
        <div class="space-y-3">
          {#each subfields as f (f.name)}
            <div><span class="label">{f.label || f.name}</span><FieldInput def={f} bind:value={value[i][f.name]} depth={depth + 1} /></div>
          {/each}
        </div>
      </div>
    {/each}
    <button type="button" class="btn" onclick={addRow}>+ Add item</button>
  </div>
{:else if t === 'json'}
  <textarea class="input font-mono" rows="5" value={typeof value === 'string' ? value : JSON.stringify(value ?? null, null, 2)} oninput={(e) => { const s = (e.target as HTMLTextAreaElement).value; try { value = JSON.parse(s); } catch { value = s; } }}></textarea>
{:else}
  <input class="input" type="text" bind:value />
{/if}
