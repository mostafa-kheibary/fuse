<script lang="ts">
  import { api, fieldList, type ContentType, type FieldDef } from '../lib/api';
  import { act, loader } from '../lib/state.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import DataState from '../components/DataState.svelte';
  import Modal from '../components/Modal.svelte';

  const L = loader(async () => (await api.contentTypes.list()).items, [] as ContentType[]);
  let edit = $state<any>(null);
  const TYPES = ['text', 'textarea', 'richtext', 'number', 'boolean', 'date', 'select', 'multiselect', 'media', 'image', 'url', 'email', 'color', 'json', 'repeater', 'object'];
  function open(t?: ContentType) {
    edit = t ? { ...t, _orig: t.name, fields: fieldList(t.fields).map((f) => ({ ...f, optionsText: (f.options || []).map((o: any) => (typeof o === 'object' ? o.value : o)).join(',') })) } : { name: '', label: '', fields: [], _new: true };
  }
  async function save() {
    const fields = edit.fields.map((f: any) => {
      const o: FieldDef = { name: f.name, label: f.label || undefined, type: f.type, required: !!f.required };
      if (f.optionsText) o.options = f.optionsText.split(',').map((s: string) => s.trim()).filter(Boolean);
      if (f.fields) o.fields = f.fields;
      return o;
    });
    const body = { name: edit.name, label: edit.label, fields };
    const r = await act(() => (edit._new ? api.contentTypes.create(body) : api.contentTypes.update(edit._orig, body)), 'Content type saved');
    if (r !== undefined) { edit = null; L.reload(); }
  }
  async function remove(t: ContentType) { if (confirm('Delete type ' + t.name + '?') && (await act(() => api.contentTypes.remove(t.name), 'Deleted')) !== undefined) L.reload(); }
</script>
<PageHeader title="Content types"><button class="btn btn-primary" onclick={() => open()}>New content type</button></PageHeader>
<DataState loading={L.s.loading} error={L.s.error} missing={L.s.missing} empty={!L.s.data.length} onretry={L.reload}>
  <div class="card overflow-auto p-0"><table class="w-full"><thead class="border-b bg-slate-50"><tr><th class="th">Name</th><th class="th">Label</th><th class="th">Fields</th><th></th></tr></thead>
    <tbody>{#each L.s.data as t (t.name)}<tr class="border-b last:border-0"><td class="td"><a class="text-indigo-600" href={'#/content/' + t.name}>{t.name}</a></td><td class="td">{t.label || ''}</td><td class="td">{fieldList(t.fields).map((f) => f.name).join(', ')}</td>
      <td class="td text-right"><button class="btn" onclick={() => open(t)}>Edit</button> <button class="btn" onclick={() => remove(t)}>Delete</button></td></tr>{/each}</tbody></table></div>
</DataState>
{#if edit}
  <Modal title={edit._new ? 'New content type' : 'Edit ' + edit.name} onclose={() => (edit = null)} wide>
    <div class="space-y-3">
      <div class="grid grid-cols-2 gap-3">
        <div><label class="label" for="tn">Name (slug)</label><input id="tn" class="input" bind:value={edit.name} disabled={!edit._new} /></div>
        <div><label class="label" for="tl">Label</label><input id="tl" class="input" bind:value={edit.label} /></div>
      </div>
      <div class="label">Fields</div>
      {#each edit.fields as f, i}
        <div class="grid grid-cols-12 items-center gap-2">
          <input class="input col-span-3" placeholder="name" bind:value={f.name} />
          <input class="input col-span-3" placeholder="label" bind:value={f.label} />
          <select class="input col-span-2" bind:value={f.type}>{#each TYPES as t}<option>{t}</option>{/each}</select>
          <input class="input col-span-2" placeholder="options a,b" bind:value={f.optionsText} />
          <label class="col-span-1 text-xs"><input type="checkbox" bind:checked={f.required} /> req</label>
          <button class="btn col-span-1 !px-2" onclick={() => (edit.fields = edit.fields.filter((_: any, j: number) => j !== i))}>✕</button>
        </div>
      {/each}
      <button class="btn" onclick={() => (edit.fields = [...edit.fields, { name: '', type: 'text' }])}>+ Add field</button>
      <div class="flex justify-end gap-2"><button class="btn" onclick={() => (edit = null)}>Cancel</button><button class="btn btn-primary" onclick={save}>Save</button></div>
    </div>
  </Modal>
{/if}
