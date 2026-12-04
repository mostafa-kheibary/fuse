<script lang="ts">
  import { onMount } from 'svelte';
  import { api, fieldList, ApiError, type ContentItem, type ContentType, type Term, type Revision, type Relation, type Status as St, type ContentBody } from '../lib/api';
  import { act, loader, go, can, notify, errMsg, guardLeave, confirmAction, fmtDate, slugify } from '../lib/state.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import StateView from '../components/StateView.svelte';
  import FieldInput from '../components/FieldInput.svelte';
  import Field from '../components/Field.svelte';
  import Status from '../components/Status.svelte';
  import Icon from '../components/Icon.svelte';

  let { type, id }: { type: string; id: string } = $props();
  // svelte-ignore state_referenced_locally
  const isNew = id === 'new';

  const types = loader(() => api.contentTypes.list(), [] as ContentType[]);
  const ct = $derived(types.s.data.find((t) => t.name === type));
  const fields = $derived(fieldList(ct?.fields).filter((f) => f.name !== 'title' && f.name !== 'slug'));
  const typeLabel = $derived((ct?.label || type).replace(/s$/, ''));
  const cats = loader(() => api.categories.list(), [] as Term[]);
  const allTags = loader(() => api.tags.list(), [] as Term[]);

  type Form = { title: string; slug: string; excerpt: string; data: Record<string, any>; seo: { title: string; description: string }; category_ids: string[]; tags: string[]; status: St; publish_at: string };
  const blank = (): Form => ({ title: '', slug: '', excerpt: '', data: {}, seo: { title: '', description: '' }, category_ids: [], tags: [], status: 'draft', publish_at: '' });
  let form = $state<Form>(blank());
  let item = $state<ContentItem | null>(null);
  let saved = $state(JSON.stringify(blank()));
  const dirty = $derived(JSON.stringify(form) !== saved);
  let loadError = $state(''); let loadStatus = $state(0); let loading = $state(!isNew);
  let busy = $state(false);
  let titleError = $state(''); let saveError = $state('');

  const toLocal = (iso?: string | null) => {
    if (!iso) return '';
    const d = new Date(iso); if (isNaN(+d)) return '';
    const p = (n: number) => String(n).padStart(2, '0');
    return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}T${p(d.getHours())}:${p(d.getMinutes())}`;
  };
  function fill(c: ContentItem) {
    item = c;
    form = {
      title: c.title ?? '', slug: c.slug ?? '', excerpt: c.excerpt ?? '', data: { ...(c.data ?? {}) },
      seo: { title: c.seo?.title ?? '', description: c.seo?.description ?? '' },
      category_ids: (c.categories ?? []).map((x) => x.id), tags: (c.tags ?? []).map((x) => x.name),
      status: c.status, publish_at: toLocal(c.publish_at)
    };
    saved = JSON.stringify(form);
  }
  async function load() {
    if (isNew) return;
    loading = true; loadError = '';
    try { fill(await api.content.get(id)); loadRevs(); loadRels(); }
    catch (e) { loadError = errMsg(e); loadStatus = e instanceof ApiError ? e.status : 0; }
    finally { loading = false; }
  }
  onMount(() => {
    load();
    const off = guardLeave(() => dirty);
    const key = (e: KeyboardEvent) => { if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 's') { e.preventDefault(); save(); } };
    window.addEventListener('keydown', key);
    return () => { off(); window.removeEventListener('keydown', key); };
  });

  function body(status: St): ContentBody {
    const b: ContentBody = {
      title: form.title.trim(), slug: form.slug.trim() || undefined, excerpt: form.excerpt, data: form.data,
      seo: form.seo, category_ids: form.category_ids, tags: form.tags, status
    };
    if (status === 'scheduled') b.publish_at = new Date(form.publish_at).toISOString();
    if (isNew) b.content_type = type;
    return b;
  }
  /** Save with the given status (defaults to the current one). */
  async function save(status: St = form.status, ok = 'Saved') {
    titleError = ''; saveError = '';
    if (!form.title.trim()) { titleError = 'Enter a title before saving.'; document.getElementById('c-title')?.focus(); return; }
    if (status === 'scheduled' && !form.publish_at) { saveError = 'Choose a publish date and time to schedule this item.'; return; }
    busy = true;
    try {
      const r = isNew ? await api.content.create(body(status)) : await api.content.update(id, body(status));
      fill(r);
      notify('success', ok);
      if (isNew) go(`/content/${type}/${r.id}`); else { loadRevs(); }
    } catch (e) { saveError = errMsg(e); }
    finally { busy = false; }
  }
  async function remove() {
    if (!(await confirmAction({ title: `Delete “${form.title || 'Untitled'}”?`, body: 'The item and its revision history are removed for good. This cannot be undone.', confirm: 'Delete item', danger: true }))) return;
    if ((await act(() => api.content.remove(id), 'Deleted')) !== undefined) { saved = JSON.stringify(form); go('/content/' + type); }
  }

  // ---- taxonomy
  let tagInput = $state('');
  function addTag() {
    const t = tagInput.trim().replace(/^#/, '');
    if (t && !form.tags.some((x) => x.toLowerCase() === t.toLowerCase())) form.tags = [...form.tags, t];
    tagInput = '';
  }
  const toggleCat = (cid: string) => (form.category_ids = form.category_ids.includes(cid) ? form.category_ids.filter((x) => x !== cid) : [...form.category_ids, cid]);

  // ---- revisions
  let revs = $state<Revision[]>([]); let revError = $state('');
  async function loadRevs() { try { revs = await api.content.revisions(id); revError = ''; } catch (e) { revError = errMsg(e); } }
  async function restore(r: Revision) {
    const ok = await confirmAction({
      title: `Restore revision ${r.revision}?`,
      body: `The title, text, fields and SEO from ${fmtDate(r.created_at)} replace the current version, and the item becomes a draft.${dirty ? ' Your unsaved changes on this page are discarded.' : ''}`,
      confirm: 'Restore revision'
    });
    if (!ok) return;
    const c = await act(() => api.content.restore(id, r.revision), `Restored revision ${r.revision} as a draft`);
    if (c) { fill(c); loadRevs(); }
  }

  // ---- relationships (saved immediately, separate from the form)
  let rels = $state<{ outgoing: Relation[]; incoming: Relation[] }>({ outgoing: [], incoming: [] });
  let relError = $state('');
  let relType = $state(''); let relQ = $state(''); let relKind = $state('related');
  let relResults = $state<ContentItem[] | null>(null);
  async function loadRels() { try { rels = await api.content.relationships(id); relError = ''; } catch (e) { relError = errMsg(e); } }
  async function findRel(e: SubmitEvent) {
    e.preventDefault();
    try { relResults = (await api.content.list({ type: relType || type, q: relQ, limit: 8 })).items.filter((c) => c.id !== id); }
    catch (err) { relResults = []; notify('error', errMsg(err)); }
  }
  async function setRels(list: { to_id: string; kind?: string }[], ok: string) {
    const r = await act(() => api.content.setRelationships(id, list), ok);
    if (r) rels = r;
  }
  const linkTo = (c: ContentItem) => setRels([...rels.outgoing.map((r) => ({ to_id: r.id, kind: r.kind })), { to_id: c.id, kind: relKind.trim() || 'related' }], `Linked “${c.title}”`);
  const unlink = (r: Relation) => setRels(rels.outgoing.filter((x) => !(x.id === r.id && x.kind === r.kind)).map((x) => ({ to_id: x.id, kind: x.kind })), `Removed the link to “${r.title}”`);

  const canPublish = can('content.publish');
  const live = $derived(item?.status === 'published');
</script>

{#if loading}
  <StateView kind="loading" title="Loading the {typeLabel.toLowerCase()}" />
{:else if loadError}
  <PageHeader title={loadStatus === 404 ? 'Item not found' : 'Could not open this item'} back={{ href: '#/content/' + type, label: 'Back to ' + (ct?.label || type) }} />
  <StateView kind={loadStatus === 403 ? 'forbidden' : 'error'} title={loadStatus === 404 ? 'This item does not exist. It may have been deleted.' : loadError} onretry={loadStatus === 404 ? undefined : load} />
{:else}
  <PageHeader title={isNew ? 'New ' + typeLabel.toLowerCase() : form.title || 'Untitled'} docTitle={isNew ? 'New ' + typeLabel.toLowerCase() : 'Edit ' + (form.title || 'item')} back={{ href: type === 'article' ? '#/blog' : '#/content/' + type, label: 'Back to ' + (type === 'article' ? 'Blog' : ct?.label || type) }}>
    {#snippet meta()}
      <p class="mt-2 flex flex-wrap items-center gap-x-3 gap-y-1">
        {#if item}<Status value={item.status} />{:else}<Status value="draft" label="Not saved yet" />{/if}
        {#if dirty}<span class="text-dense font-medium text-warning" role="status">Unsaved changes</span>{:else if item}<span class="meta">Saved {fmtDate(item.updated_at)}</span>{/if}
      </p>
    {/snippet}
    {#if live || item?.status === 'scheduled'}
      <button type="button" class="btn btn-primary" disabled={busy || !dirty} onclick={() => save(form.status, 'Changes saved')}>{busy ? 'Saving' : 'Save changes'}</button>
    {:else}
      <button type="button" class="btn" disabled={busy} onclick={() => save('draft', 'Draft saved')}>{busy ? 'Saving' : 'Save draft'}</button>
      {#if canPublish}<button type="button" class="btn btn-primary" disabled={busy} onclick={() => save('published', 'Published')}>Publish</button>{/if}
    {/if}
  </PageHeader>

  {#if saveError}
    <div class="mb-6 flex items-start gap-2 rounded-xl border border-danger/30 bg-danger/5 px-4 py-3" role="alert">
      <Icon name="alert" class="mt-[3px] text-danger" /><p><span class="font-semibold text-danger">Not saved.</span> {saveError}</p>
    </div>
  {/if}

  <div class="grid gap-x-12 gap-y-10 lg:grid-cols-[minmax(0,1fr)_340px]">
    <div class="min-w-0 space-y-6">
      <Field label="Title" id="c-title" required error={titleError}>
        {#snippet children({ id: fid, describedby, invalid })}
          <input id={fid} aria-describedby={describedby} aria-invalid={invalid} class="control !min-h-[52px] font-serif !text-[24px] font-medium" bind:value={form.title}
            onblur={() => { if (isNew && !form.slug && form.title) form.slug = slugify(form.title); }} />
        {/snippet}
      </Field>
      <Field label="Slug" hint="The last part of the URL. Leave empty to make one from the title.">
        {#snippet children({ id: fid, describedby })}<input id={fid} aria-describedby={describedby} class="control mono !text-[14px]" bind:value={form.slug} placeholder={slugify(form.title) || 'my-article'} />{/snippet}
      </Field>
      <Field label="Excerpt" hint="A short summary shown in lists, feeds and link previews.">
        {#snippet children({ id: fid, describedby })}<textarea id={fid} aria-describedby={describedby} class="control" rows="2" bind:value={form.excerpt}></textarea>{/snippet}
      </Field>
      {#if fields.length}
        <div class="space-y-6 border-t border-rule pt-6">
          {#each fields as f (f.name)}<FieldInput def={f} bind:value={form.data[f.name]} />{/each}
        </div>
      {:else if types.s.loaded}
        <p class="meta border-t border-rule pt-6">The {ct?.label || type} content type has no fields beyond title, slug and excerpt.</p>
      {/if}
    </div>

    <aside class="min-w-0 space-y-5" aria-label="Item settings">
      <section class="card card-pad" aria-labelledby="p-pub">
        <h2 id="p-pub" class="section-title">Publishing</h2>
        <dl class="mt-3 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1.5">
          <dt class="text-muted">Status</dt><dd>{#if item}<Status value={item.status} />{:else}Not saved yet{/if}</dd>
          {#if item?.published_at}<dt class="text-muted">Published</dt><dd>{fmtDate(item.published_at)}</dd>{/if}
          {#if item?.status === 'scheduled' && item.publish_at}<dt class="text-muted">Publishes</dt><dd>{fmtDate(item.publish_at)}</dd>{/if}
          {#if item?.author_name}<dt class="text-muted">Author</dt><dd>{item.author_name}</dd>{/if}
        </dl>
        {#if canPublish}
          <div class="mt-4 space-y-2">
            {#if item?.status !== 'published'}
              <Field label={item?.status === 'scheduled' ? 'Change the publish time' : 'Publish later'} hint="Uses your computer’s time zone.">
                {#snippet children({ id: fid, describedby })}<input id={fid} aria-describedby={describedby} type="datetime-local" class="control control-sm" bind:value={form.publish_at} />{/snippet}
              </Field>
              <button type="button" class="btn btn-sm" disabled={busy || !form.publish_at} onclick={() => save('scheduled', 'Scheduled for ' + fmtDate(new Date(form.publish_at).toISOString()))}>{item?.status === 'scheduled' ? 'Reschedule' : 'Schedule'}</button>
            {/if}
            <div class="flex flex-wrap gap-2 pt-2">
              {#if item?.status === 'scheduled' || item?.status === 'archived'}<button type="button" class="btn btn-sm" disabled={busy} onclick={() => save('published', 'Published')}>Publish now</button>{/if}
              {#if item?.status === 'scheduled'}<button type="button" class="btn btn-quiet btn-sm" disabled={busy} onclick={() => save('draft', 'Schedule cancelled, item is a draft')}>Cancel schedule</button>{/if}
              {#if live}<button type="button" class="btn btn-sm" disabled={busy} onclick={() => save('draft', 'Unpublished, item is a draft')}>Unpublish</button>{/if}
              {#if item && item.status !== 'archived'}<button type="button" class="btn btn-quiet btn-sm" disabled={busy} onclick={() => save('archived', 'Archived')}>Archive</button>{/if}
            </div>
          </div>
        {:else}
          <p class="meta mt-3">Publishing needs the content.publish permission. Save a draft and ask an editor to publish it.</p>
        {/if}
        {#if !isNew && can('content.delete')}<button type="button" class="btn btn-quiet btn-sm is-danger mt-3 -ml-2" onclick={remove}>Delete this item</button>{/if}
      </section>

      <section class="card card-pad" aria-labelledby="p-tax">
        <h2 id="p-tax" class="section-title">Categories and tags</h2>
        <fieldset class="mt-3">
          <legend class="label-sm mb-1.5">Categories</legend>
          {#if cats.s.data.length}
            <div class="max-h-48 space-y-1 overflow-y-auto">
              {#each cats.s.data as c (c.id)}<label class="flex min-h-8 items-center gap-2"><input type="checkbox" checked={form.category_ids.includes(c.id)} onchange={() => toggleCat(c.id)} />{c.name}</label>{/each}
            </div>
          {:else}<p class="meta">No categories yet.{#if can('taxonomy.manage')} <a href="#/blog/categories">Create one</a>{/if}</p>{/if}
        </fieldset>
        <div class="mt-4">
          <label class="label-sm mb-1.5 block" for="tag-in">Tags</label>
          {#if form.tags.length}
            <ul class="mb-2 flex flex-wrap gap-1.5" aria-label="Current tags">
              {#each form.tags as t (t)}
                <li class="inline-flex items-center gap-1 rounded-lg border border-rule bg-paper py-0.5 pr-0.5 pl-2 text-dense">{t}
                  <button type="button" class="btn btn-quiet h-6 min-h-6 w-6 !px-0" aria-label="Remove tag {t}" onclick={() => (form.tags = form.tags.filter((x) => x !== t))}><Icon name="close" size={12} /></button></li>
              {/each}
            </ul>
          {/if}
          <div class="flex gap-2">
            <input id="tag-in" class="control control-sm" list="tag-list" bind:value={tagInput} placeholder="Type a tag" aria-describedby="tag-h" onkeydown={(e) => { if (e.key === 'Enter' || e.key === ',') { e.preventDefault(); addTag(); } }} />
            <button type="button" class="btn btn-sm" onclick={addTag} disabled={!tagInput.trim()}>Add tag</button>
          </div>
          <p id="tag-h" class="field-hint">New tags are created when you save.</p>
          <datalist id="tag-list">{#each allTags.s.data as t (t.id)}<option value={t.name}></option>{/each}</datalist>
        </div>
      </section>

      <section class="card card-pad" aria-labelledby="p-seo">
        <h2 id="p-seo" class="section-title">Search and sharing</h2>
        <div class="mt-3 space-y-4">
          <Field label="SEO title" hint="Leave empty to use the title.">{#snippet children({ id: fid, describedby })}<input id={fid} aria-describedby={describedby} class="control control-sm" bind:value={form.seo.title} placeholder={form.title} />{/snippet}</Field>
          <Field label="Meta description" hint="Shown under the title in search results.">{#snippet children({ id: fid, describedby })}<textarea id={fid} aria-describedby={describedby} class="control control-sm" rows="3" bind:value={form.seo.description}></textarea>{/snippet}</Field>
        </div>
      </section>

      {#if !isNew}
        <section class="card card-pad" aria-labelledby="p-rel">
          <h2 id="p-rel" class="section-title">Related content</h2>
          {#if relError}<p class="mt-2 text-danger" role="alert">{relError}</p>{/if}
          {#if rels.outgoing.length}
            <ul class="mt-2">
              {#each rels.outgoing as r (r.id + r.kind)}
                <li class="flex items-start justify-between gap-2 border-b border-rule py-2">
                  <span class="min-w-0"><a href={`#/content/${r.content_type}/${r.id}`} class="break-words">{r.title}</a><span class="meta block">{r.kind} · {r.content_type}</span></span>
                  <button type="button" class="btn btn-quiet btn-sm" onclick={() => unlink(r)} aria-label="Remove link to {r.title}">Remove</button>
                </li>
              {/each}
            </ul>
          {:else}<p class="meta mt-2">This item links to nothing yet.</p>{/if}
          {#if rels.incoming.length}<p class="meta mt-2">Linked from {rels.incoming.map((r) => r.title).join(', ')}.</p>{/if}
          <form class="mt-3 space-y-2" onsubmit={findRel}>
            <p class="label-sm">Link another item</p>
            <div class="grid grid-cols-2 gap-2">
              <label class="sr-only" for="rel-type">Content type to search</label>
              <select id="rel-type" class="control control-sm" bind:value={relType}>{#each types.s.data as t (t.name)}<option value={t.name === type ? '' : t.name}>{t.label || t.name}</option>{/each}</select>
              <label class="sr-only" for="rel-kind">Kind of link</label>
              <input id="rel-kind" class="control control-sm" bind:value={relKind} placeholder="Kind, e.g. related" />
            </div>
            <div class="flex gap-2">
              <label class="sr-only" for="rel-q">Search by title</label>
              <input id="rel-q" type="search" class="control control-sm" bind:value={relQ} placeholder="Search by title" />
              <button class="btn btn-sm">Find</button>
            </div>
          </form>
          {#if relResults}
            {#if relResults.length}
              <ul class="mt-2">{#each relResults as c (c.id)}
                <li class="flex items-center justify-between gap-2 border-b border-rule py-1.5"><span class="min-w-0 truncate">{c.title}</span><button type="button" class="btn btn-sm" onclick={() => linkTo(c)} aria-label="Link {c.title}">Link</button></li>
              {/each}</ul>
            {:else}<p class="meta mt-2">No items match. Try another word or type.</p>{/if}
          {/if}
        </section>

        <section class="card card-pad" aria-labelledby="p-rev">
          <h2 id="p-rev" class="section-title">Revisions</h2>
          {#if revError}<p class="mt-2 text-danger" role="alert">{revError}</p>
          {:else if revs.length}
            <ol class="mt-1 max-h-[360px] overflow-y-auto">
              {#each revs as r, i (r.revision)}
                <li class="flex items-start justify-between gap-2 border-b border-rule py-2">
                  <span class="min-w-0">
                    <span class="font-medium">Revision {r.revision}</span>{#if i === 0}<span class="meta">{' '}(current)</span>{/if}
                    <span class="meta block">{fmtDate(r.created_at)} · {r.snapshot?.status ?? ''}</span>
                    {#if r.snapshot?.title && r.snapshot.title !== form.title}<span class="block truncate text-dense">“{r.snapshot.title}”</span>{/if}
                  </span>
                  {#if i > 0}<button type="button" class="btn btn-quiet btn-sm" onclick={() => restore(r)} aria-label="Restore revision {r.revision}">Restore</button>{/if}
                </li>
              {/each}
            </ol>
          {:else}<p class="meta mt-2">No revisions yet. One is kept each time you save.</p>{/if}
        </section>
      {/if}
    </aside>
  </div>
{/if}
