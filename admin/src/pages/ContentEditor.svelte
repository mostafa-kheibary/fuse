<script lang="ts">
  import { api, fieldList, type ContentItem, type ContentType } from '../lib/api';
  import { act, go, loader } from '../lib/state.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import DataState from '../components/DataState.svelte';
  import FieldInput from '../components/FieldInput.svelte';

  let { type, id }: { type: string; id: string } = $props();
  const isNew = $derived(id === 'new');
  // svelte-ignore state_referenced_locally
  const T = loader(async () => {
    try { return await api.contentTypes.get(type); } catch { return (await api.contentTypes.list()).items.find((t) => t.name === type) ?? ({ name: type, fields: [] } as ContentType); }
  }, { name: type, fields: [] } as ContentType);
  const fields = $derived(fieldList(T.s.data.fields));
  const cats = loader(async () => (await api.categories.list()).items, [] as any[]);
  const tags = loader(async () => (await api.tags.list()).items, [] as any[]);

  let item = $state<any>({ title: '', slug: '', status: 'draft', data: {}, category_ids: [], tag_ids: [], seo: { title: '', description: '' }, scheduled_at: '' });
  let revs = $state<any[]>([]);
  let loading = $state(false); let error = $state('');

  async function load() {
    if (isNew) return;
    loading = true; error = '';
    try {
      const c: any = await api.content.get(id);
      const d = c.data ?? c;
      item = { ...item, ...d, data: { ...(d.data ?? d.fields ?? {}) }, seo: { title: '', description: '', ...(d.seo ?? {}) }, category_ids: d.category_ids ?? (d.categories || []).map((x: any) => x.id ?? x) ?? [], tag_ids: d.tag_ids ?? (d.tags || []).map((x: any) => x.id ?? x) ?? [] };
      api.content.revisions(id).then((r) => (revs = r.items)).catch(() => (revs = []));
    } catch (e) { error = (e as Error).message; } finally { loading = false; }
  }
  $effect(() => { id; load(); });
  function slugify() { if (!item.slug && item.title) item.slug = item.title.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, ''); }
  function body(status?: string) {
    return { content_type: type, type, title: item.title, slug: item.slug, status: status ?? item.status, data: item.data, fields: item.data, seo: item.seo, scheduled_at: item.scheduled_at || null, publish_at: item.scheduled_at || null, category_ids: item.category_ids, tag_ids: item.tag_ids };
  }
  async function save(publish = false) {
    slugify();
    const r: any = await act(async () => {
      const saved = isNew ? await api.content.create(body()) : await api.content.update(id, body());
      const sid = (saved as any)?.id ?? (saved as any)?.data?.id ?? id;
      if (publish) await api.content.publish(sid);
      return sid;
    }, publish ? 'Published' : 'Saved');
    if (r === undefined) return;
    if (isNew) go('/content/' + type + '/' + r); else load();
  }
  async function restore(rv: any) { if (confirm('Restore this revision?') && (await act(() => api.content.restore(id, rv.id), 'Restored')) !== undefined) load(); }
  const toggle = (k: 'category_ids' | 'tag_ids', v: string) => (item[k] = item[k].includes(v) ? item[k].filter((x: string) => x !== v) : [...item[k], v]);
</script>
<PageHeader title={(isNew ? 'New ' : 'Edit ') + (T.s.data.label || type)} sub={item.status ? 'Status: ' + item.status : ''}>
  <a class="btn" href={'#/content/' + type}>Back</a>
  <button class="btn" onclick={() => save(false)}>Save draft</button>
  <button class="btn btn-primary" onclick={() => save(true)}>Publish</button>
</PageHeader>
<DataState {loading} {error}>
  <div class="grid gap-4 lg:grid-cols-3">
    <div class="card space-y-4 lg:col-span-2">
      <div><label class="label" for="ct">Title</label><input id="ct" class="input" bind:value={item.title} onblur={slugify} /></div>
      <div><label class="label" for="cs">Slug</label><input id="cs" class="input" bind:value={item.slug} /></div>
      {#each fields.filter((f) => f.name !== 'title' && f.name !== 'slug') as f (f.name)}
        <div>{#if f.type !== 'boolean'}<span class="label">{f.label || f.name}{f.required ? ' *' : ''}</span>{/if}<FieldInput def={f} bind:value={item.data[f.name]} /></div>
      {/each}
      {#if !fields.length}<p class="text-sm text-slate-400">This content type defines no custom fields.</p>{/if}
    </div>
    <div class="space-y-4">
      <div class="card space-y-3">
        <div><label class="label" for="st">Status</label><select id="st" class="input" bind:value={item.status}><option value="draft">Draft</option><option value="published">Published</option><option value="scheduled">Scheduled</option></select></div>
        <div><label class="label" for="sc">Scheduled publish</label><input id="sc" class="input" type="datetime-local" bind:value={item.scheduled_at} /></div>
      </div>
      <div class="card space-y-3"><div class="label">SEO</div>
        <input class="input" placeholder="SEO title" bind:value={item.seo.title} />
        <textarea class="input" rows="2" placeholder="Meta description" bind:value={item.seo.description}></textarea>
      </div>
      {#if type === 'article' || type === 'post'}
        <div class="card space-y-2"><div class="label">Categories</div>
          {#each cats.s.data as c (c.id)}<label class="mr-3 inline-flex items-center gap-1 text-sm"><input type="checkbox" checked={item.category_ids.includes(c.id)} onchange={() => toggle('category_ids', c.id)} />{c.name}</label>{/each}
          <div class="label mt-2">Tags</div>
          {#each tags.s.data as c (c.id)}<label class="mr-3 inline-flex items-center gap-1 text-sm"><input type="checkbox" checked={item.tag_ids.includes(c.id)} onchange={() => toggle('tag_ids', c.id)} />{c.name}</label>{/each}
        </div>
      {/if}
      {#if !isNew}
        <div class="card"><div class="label">Revisions</div>
          {#each revs as r (r.id)}<div class="flex items-center justify-between border-b py-1 text-xs last:border-0"><span>{r.created_at ? new Date(r.created_at).toLocaleString() : r.id}</span><button class="btn !px-2 !py-0.5" onclick={() => restore(r)}>Restore</button></div>{:else}<p class="text-xs text-slate-400">No revisions.</p>{/each}
        </div>
      {/if}
    </div>
  </div>
</DataState>
