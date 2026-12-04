<script lang="ts">
  import { api, type ContentItem, type ContentType } from '../lib/api';
  import { act, loader, go } from '../lib/state.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import DataState from '../components/DataState.svelte';

  let { type = '' }: { type?: string } = $props();
  const T = loader(async () => (await api.contentTypes.list()).items, [] as ContentType[]);
  let status = $state(''); let q = $state('');
  const L = loader(async () => (type ? (await api.content.list({ type, status, q })).items : []), [] as ContentItem[]);
  $effect(() => { void type; void status; L.reload(); });
  async function remove(c: ContentItem) { if (confirm('Delete "' + (c.title || c.slug) + '"?') && (await act(() => api.content.remove(c.id), 'Deleted')) !== undefined) L.reload(); }
  async function toggle(c: ContentItem) { await act(() => (c.status === 'published' ? api.content.unpublish(c.id) : api.content.publish(c.id)), 'Updated'); L.reload(); }
</script>
{#if !type}
  <PageHeader title="Content" sub="Choose a content type" />
  <DataState loading={T.s.loading} error={T.s.error} missing={T.s.missing} empty={!T.s.data.length} emptyText="No content types defined." onretry={T.reload}>
    <div class="grid gap-3 md:grid-cols-3">{#each T.s.data as t (t.name)}<a class="card hover:border-indigo-400" href={'#/content/' + t.name}><div class="font-semibold">{t.label || t.name}</div><div class="text-xs text-slate-500">{t.name}</div></a>{/each}</div>
  </DataState>
{:else}
  <PageHeader title={T.s.data.find((t) => t.name === type)?.label || type}>
    <input class="input !w-44" placeholder="Search…" bind:value={q} onchange={L.reload} />
    <select class="input !w-32" bind:value={status}><option value="">All</option><option value="draft">Draft</option><option value="published">Published</option></select>
    <button class="btn btn-primary" onclick={() => go('/content/' + type + '/new')}>New</button>
  </PageHeader>
  <DataState loading={L.s.loading} error={L.s.error} missing={L.s.missing} empty={!L.s.data.length} onretry={L.reload}>
    <div class="card overflow-auto p-0"><table class="w-full"><thead class="border-b bg-slate-50"><tr><th class="th">Title</th><th class="th">Slug</th><th class="th">Status</th><th class="th">Updated</th><th></th></tr></thead>
      <tbody>{#each L.s.data as c (c.id)}<tr class="border-b last:border-0">
        <td class="td"><a class="text-indigo-600" href={'#/content/' + type + '/' + c.id}>{c.title || '(untitled)'}</a></td><td class="td">{c.slug}</td>
        <td class="td"><span class="badge">{c.status}</span></td><td class="td">{c.updated_at ? new Date(c.updated_at).toLocaleString() : ''}</td>
        <td class="td text-right"><button class="btn" onclick={() => toggle(c)}>{c.status === 'published' ? 'Unpublish' : 'Publish'}</button> <button class="btn" onclick={() => remove(c)}>Delete</button></td></tr>{/each}</tbody></table></div>
  </DataState>
{/if}
