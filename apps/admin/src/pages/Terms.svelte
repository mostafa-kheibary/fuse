<script lang="ts">
  import type { Snippet } from 'svelte';
  import { api, type Term } from '../lib/api';
  import { act, loader, can, confirmAction, slugify, plural } from '../lib/state.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import Loadable from '../components/Loadable.svelte';
  import Dialog from '../components/Dialog.svelte';
  import Field from '../components/Field.svelte';

  // Categories and tags. Counts are published items, as the API reports them.
  let { kind, nav }: { kind: 'categories' | 'tags'; nav?: Snippet } = $props();
  // svelte-ignore state_referenced_locally
  const A = api[kind];
  const L = loader(() => A.list(), [] as Term[]);
  const one = $derived(kind === 'categories' ? 'category' : 'tag');
  const manage = can('taxonomy.manage');

  let edit = $state<{ id?: string; name: string; slug: string; description: string; parent_id: string } | null>(null);
  let error = $state('');
  let busy = $state(false);
  function open(t?: Term) {
    error = '';
    edit = t ? { id: t.id, name: t.name, slug: t.slug, description: t.description ?? '', parent_id: t.parent_id ?? '' } : { name: '', slug: '', description: '', parent_id: '' };
  }
  async function save(e: SubmitEvent) {
    e.preventDefault();
    if (!edit) return;
    if (!edit.name.trim()) { error = 'Enter a name.'; return; }
    busy = true;
    const body: any = { name: edit.name.trim(), slug: edit.slug.trim() || undefined };
    if (kind === 'categories') { body.description = edit.description; body.parent_id = edit.parent_id || null; }
    const r = await act(() => (edit!.id ? A.update(edit!.id, body) : A.create(body)), edit.id ? `Saved ${one} ${body.name}` : `Created ${one} ${body.name}`);
    busy = false;
    if (r !== undefined) { edit = null; L.reload(); }
  }
  async function remove(t: Term) {
    if (!(await confirmAction({ title: `Delete the ${one} “${t.name}”?`, body: `Items filed under it stay published; they just lose this ${one}.`, confirm: `Delete ${one}`, danger: true }))) return;
    if ((await act(() => A.remove(t.id), `Deleted ${one} ${t.name}`)) !== undefined) L.reload();
  }
  const parentName = (id?: string | null) => L.s.data.find((c) => c.id === id)?.name;
</script>

<PageHeader title="Blog" docTitle={kind === 'categories' ? 'Categories' : 'Tags'} description={kind === 'categories' ? 'Categories group articles into sections. Each article can sit in several.' : 'Tags are free-form labels. Writers can also add new tags from the article editor.'}>
  {#if manage}<button type="button" class="btn btn-primary" onclick={() => open()}>New {one}</button>{/if}
</PageHeader>
{@render nav?.()}

<Loadable s={L.s} what={kind} onretry={L.reload} empty={!L.s.data.length}
  emptyTitle="No {kind} yet." emptyBody={manage ? `Create a ${one}, then file articles under it from the article editor.` : `Someone with the taxonomy permission can create ${kind}.`}>
  {#snippet emptyAction()}{#if manage}<button type="button" class="btn btn-primary btn-sm" onclick={() => open()}>New {one}</button>{/if}{/snippet}
  <table class="ruled stack">
    <thead><tr><th scope="col">Name</th><th scope="col">Slug</th>{#if kind === 'categories'}<th scope="col">Parent</th>{/if}<th scope="col">Published items</th><th scope="col"><span class="sr-only">Actions</span></th></tr></thead>
    <tbody>
      {#each L.s.data as t (t.id)}
        <tr>
          <td class="cell-primary" data-label="Name"><span class="font-medium">{t.name}</span>{#if t.description}<div class="meta">{t.description}</div>{/if}</td>
          <td data-label="Slug" class="mono">{t.slug}</td>
          {#if kind === 'categories'}<td data-label="Parent">{parentName(t.parent_id) ?? ''}</td>{/if}
          <td data-label="Published items"><a href={`#/blog?${one === 'category' ? 'category' : 'tag'}=${encodeURIComponent(t.slug)}`}>{plural(Number(t.count ?? 0), 'item')}</a></td>
          <td class="cell-actions">
            {#if manage}
              <button type="button" class="btn btn-quiet btn-sm" onclick={() => open(t)} aria-label="Edit {t.name}">Edit</button>
              <button type="button" class="btn btn-quiet btn-sm is-danger" onclick={() => remove(t)} aria-label="Delete {t.name}">Delete</button>
            {/if}
          </td>
        </tr>
      {/each}
    </tbody>
  </table>
</Loadable>

{#if edit}
  <Dialog title={edit.id ? `Edit ${one}` : `New ${one}`} size="sm" dismissable={false} onclose={() => (edit = null)}>
    <form id="term-form" class="space-y-4" onsubmit={save}>
      <Field label="Name" required error={error}>{#snippet children({ id, describedby, invalid })}<input {id} aria-describedby={describedby} aria-invalid={invalid} class="control" bind:value={edit!.name} />{/snippet}</Field>
      <Field label="Slug" hint={'Used in URLs. Leave empty to make one from the name' + (edit.name ? ': ' + slugify(edit.name) : '.')}>{#snippet children({ id, describedby })}<input {id} aria-describedby={describedby} class="control mono" bind:value={edit!.slug} />{/snippet}</Field>
      {#if kind === 'categories'}
        <Field label="Description">{#snippet children({ id })}<textarea {id} class="control" rows="2" bind:value={edit!.description}></textarea>{/snippet}</Field>
        <Field label="Parent category">{#snippet children({ id })}
          <select {id} class="control" bind:value={edit!.parent_id}>
            <option value="">None (top level)</option>
            {#each L.s.data.filter((c) => c.id !== edit?.id) as c (c.id)}<option value={c.id}>{c.name}</option>{/each}
          </select>{/snippet}</Field>
      {/if}
    </form>
    {#snippet footer()}
      <button type="button" class="btn" onclick={() => (edit = null)}>Cancel</button>
      <button type="submit" form="term-form" class="btn btn-primary" disabled={busy}>{edit?.id ? 'Save changes' : `Create ${one}`}</button>
    {/snippet}
  </Dialog>
{/if}
