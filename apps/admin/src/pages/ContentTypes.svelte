<script lang="ts">
  import { api, fieldList, type ContentType, type FieldDef } from '../lib/api';
  import { act, loader, confirmAction, errMsg, notify } from '../lib/state.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import Loadable from '../components/Loadable.svelte';
  import Dialog from '../components/Dialog.svelte';
  import Field from '../components/Field.svelte';

  const L = loader(() => api.contentTypes.list(), [] as ContentType[]);
  const TYPES: { v: string; label: string }[] = [
    { v: 'text', label: 'Text (one line)' }, { v: 'textarea', label: 'Text (paragraphs)' }, { v: 'richtext', label: 'Rich text (HTML)' },
    { v: 'markdown', label: 'Markdown' }, { v: 'number', label: 'Number' }, { v: 'boolean', label: 'On / off' }, { v: 'date', label: 'Date' },
    { v: 'datetime', label: 'Date and time' }, { v: 'select', label: 'Choice (one)' }, { v: 'multiselect', label: 'Choice (several)' },
    { v: 'media', label: 'Media file' }, { v: 'image', label: 'Image' }, { v: 'url', label: 'Link (URL)' }, { v: 'email', label: 'Email' },
    { v: 'color', label: 'Colour' }, { v: 'json', label: 'JSON' }, { v: 'repeater', label: 'Repeater (list of groups)' }, { v: 'object', label: 'Group of fields' }
  ];
  const typeLabel = (v: string) => TYPES.find((t) => t.v === v)?.label ?? v;
  type Row = { name: string; label: string; type: string; required: boolean; optionsText: string; fields?: any };
  let edit = $state<{ isNew: boolean; name: string; label: string; fields: Row[] } | null>(null);
  let errors = $state<Record<string, string>>({});
  let busy = $state(false);

  function open(t?: ContentType) {
    errors = {};
    edit = t
      ? { isNew: false, name: t.name, label: t.label ?? '', fields: fieldList(t.fields).map((f) => ({ name: f.name, label: f.label ?? '', type: f.type, required: !!f.required, optionsText: (f.options || []).map((o: any) => (typeof o === 'object' ? o.value : o)).join(', '), fields: f.fields })) }
      : { isNew: true, name: '', label: '', fields: [{ name: 'title', label: 'Title', type: 'text', required: true, optionsText: '' }] };
  }
  function move(i: number, d: number) {
    if (!edit) return;
    const a = [...edit.fields]; const j = i + d; if (j < 0 || j >= a.length) return;
    [a[i], a[j]] = [a[j], a[i]]; edit.fields = a;
  }
  function validate() {
    const e: Record<string, string> = {};
    if (!edit) return e;
    if (!/^[a-z0-9_-]+$/.test(edit.name)) e.name = 'Use lowercase letters, digits, - and _ only, for example "page" or "case_study".';
    if (!edit.label.trim()) e.label = 'Enter a label, for example "Pages".';
    const seen = new Set<string>();
    edit.fields.forEach((f, i) => {
      if (!/^[a-zA-Z0-9_]+$/.test(f.name)) e['f' + i] = 'Field names use letters, digits and _ only.';
      else if (seen.has(f.name)) e['f' + i] = 'Another field already uses this name.';
      seen.add(f.name);
    });
    return e;
  }
  async function save(ev: SubmitEvent) {
    ev.preventDefault();
    if (!edit) return;
    errors = validate();
    if (Object.keys(errors).length) return;
    const fields: FieldDef[] = edit.fields.map((f) => {
      const o: FieldDef = { name: f.name, type: f.type, required: f.required };
      if (f.label.trim()) o.label = f.label.trim();
      if ((f.type === 'select' || f.type === 'multiselect') && f.optionsText.trim()) o.options = f.optionsText.split(',').map((s) => s.trim()).filter(Boolean);
      if (f.fields) o.fields = f.fields;
      return o;
    });
    busy = true;
    try {
      if (edit.isNew) await api.contentTypes.create({ name: edit.name, label: edit.label.trim(), fields });
      else await api.contentTypes.update(edit.name, { label: edit.label.trim(), fields });
      notify('success', `Saved the ${edit.label.trim()} content type`);
      edit = null; L.reload();
    } catch (e) { errors = { form: errMsg(e) }; } finally { busy = false; }
  }
  async function remove(t: ContentType) {
    if (!(await confirmAction({ title: `Delete the ${t.label || t.name} content type?`, body: 'Only a type with no items can be deleted. Its field definitions are removed.', confirm: 'Delete content type', danger: true }))) return;
    if ((await act(() => api.contentTypes.remove(t.name), `Deleted ${t.label || t.name}`)) !== undefined) L.reload();
  }
</script>

<PageHeader title="Content types" description="A content type sets the fields every item of that kind has. Title, slug, excerpt and SEO are always included.">
  <button type="button" class="btn btn-primary" onclick={() => open()}>New content type</button>
</PageHeader>

<Loadable s={L.s} what="content types" onretry={L.reload} empty={!L.s.data.length} emptyTitle="There are no content types yet." emptyBody="Create one, for example Pages or Events, to start adding content of that kind.">
  {#snippet emptyAction()}<button type="button" class="btn btn-primary btn-sm" onclick={() => open()}>New content type</button>{/snippet}
  <table class="ruled stack">
    <thead><tr><th scope="col">Type</th><th scope="col">Fields</th><th scope="col">Defined by</th><th scope="col"><span class="sr-only">Actions</span></th></tr></thead>
    <tbody>
      {#each L.s.data as t (t.name)}
        {@const fl = fieldList(t.fields)}
        <tr>
          <td class="cell-primary" data-label="Type"><a href={'#/content/' + t.name} class="font-medium">{t.label || t.name}</a><div class="mono text-muted">{t.name}</div></td>
          <td data-label="Fields" class="max-w-[420px]">{#each fl as f, i (f.name)}<span class="mono">{f.name}</span><span class="text-muted">{' '}({typeLabel(f.type).toLowerCase()}{f.required ? ', required' : ''}){i < fl.length - 1 ? ', ' : ''}</span>{/each}</td>
          <td data-label="Defined by">{#if t.plugin_id}Plugin <span class="mono">{t.plugin_id}</span>{:else}<span class="text-muted">Site</span>{/if}</td>
          <td class="cell-actions">
            <button type="button" class="btn btn-quiet btn-sm" onclick={() => open(t)} aria-label="Edit {t.label || t.name}">Edit fields</button>
            <button type="button" class="btn btn-quiet btn-sm is-danger" onclick={() => remove(t)} aria-label="Delete {t.label || t.name}">Delete</button>
          </td>
        </tr>
      {/each}
    </tbody>
  </table>
</Loadable>

{#if edit}
  <Dialog title={edit.isNew ? 'New content type' : `Edit ${edit.label || edit.name}`} size="lg" dismissable={false} onclose={() => (edit = null)}>
    <form id="ct-form" class="space-y-6" onsubmit={save} novalidate>
      <div class="grid gap-4 sm:grid-cols-2">
        <Field label="Label" hint="Shown in the admin, usually plural." error={errors.label} required>
          {#snippet children({ id, describedby, invalid })}<input {id} aria-describedby={describedby} aria-invalid={invalid} class="control" bind:value={edit!.label} placeholder="Pages" />{/snippet}
        </Field>
        <Field label="Name" hint={edit.isNew ? 'Used in URLs and the API. It cannot be changed later.' : 'The name cannot be changed.'} error={errors.name} required>
          {#snippet children({ id, describedby, invalid })}<input {id} aria-describedby={describedby} aria-invalid={invalid} class="control mono" bind:value={edit!.name} disabled={!edit!.isNew} placeholder="page" />{/snippet}
        </Field>
      </div>
      <fieldset>
        <legend class="section-title w-full">Fields</legend>
        <ol class="mt-2">
          {#each edit.fields as f, i (i)}
            <li class="border-b border-rule py-4">
              <div class="grid gap-3 sm:grid-cols-[1fr_1fr_1.2fr]">
                <div>
                  <label class="label-sm mb-1 block" for={'fn' + i}>Field name</label>
                  <input id={'fn' + i} class="control control-sm mono" bind:value={f.name} aria-invalid={!!errors['f' + i]} aria-describedby={errors['f' + i] ? 'fe' + i : undefined} />
                </div>
                <div>
                  <label class="label-sm mb-1 block" for={'fl' + i}>Label</label>
                  <input id={'fl' + i} class="control control-sm" bind:value={f.label} placeholder={f.name} />
                </div>
                <div>
                  <label class="label-sm mb-1 block" for={'ft' + i}>Kind</label>
                  <select id={'ft' + i} class="control control-sm" bind:value={f.type}>{#each TYPES as t (t.v)}<option value={t.v}>{t.label}</option>{/each}</select>
                </div>
              </div>
              {#if errors['f' + i]}<p id={'fe' + i} class="field-error">{errors['f' + i]}</p>{/if}
              {#if f.type === 'select' || f.type === 'multiselect'}
                <div class="mt-3">
                  <label class="label-sm mb-1 block" for={'fo' + i}>Choices, separated by commas</label>
                  <input id={'fo' + i} class="control control-sm" bind:value={f.optionsText} placeholder="small, medium, large" />
                </div>
              {/if}
              {#if (f.type === 'repeater' || f.type === 'object')}
                <p class="meta mt-2">{f.fields ? 'Its sub-fields are kept as they are defined.' : 'Sub-fields for this kind are defined through the API or by a plugin; this editor keeps them but cannot change them.'}</p>
              {/if}
              <div class="mt-3 flex flex-wrap items-center gap-x-4 gap-y-2">
                <label class="inline-flex min-h-8 items-center gap-2"><input type="checkbox" bind:checked={f.required} />Required to publish</label>
                <span class="ml-auto flex gap-1">
                  <button type="button" class="btn btn-quiet btn-sm" disabled={i === 0} onclick={() => move(i, -1)} aria-label="Move {f.name || 'field'} up">Move up</button>
                  <button type="button" class="btn btn-quiet btn-sm" disabled={i === edit.fields.length - 1} onclick={() => move(i, 1)} aria-label="Move {f.name || 'field'} down">Move down</button>
                  <button type="button" class="btn btn-quiet btn-sm is-danger" onclick={() => (edit!.fields = edit!.fields.filter((_, j) => j !== i))} aria-label="Remove {f.name || 'field'}">Remove</button>
                </span>
              </div>
            </li>
          {/each}
        </ol>
        <button type="button" class="btn btn-sm mt-3" onclick={() => (edit!.fields = [...edit!.fields, { name: '', label: '', type: 'text', required: false, optionsText: '' }])}>Add a field</button>
      </fieldset>
      {#if errors.form}<p class="field-error" role="alert">{errors.form}</p>{/if}
    </form>
    {#snippet footer()}
      <button type="button" class="btn" onclick={() => (edit = null)}>Cancel</button>
      <button type="submit" form="ct-form" class="btn btn-primary" disabled={busy}>{edit?.isNew ? 'Create content type' : 'Save content type'}</button>
    {/snippet}
  </Dialog>
{/if}
