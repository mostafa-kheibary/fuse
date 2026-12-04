<script lang="ts">
  import type { Snippet } from 'svelte';
  import { api, type ContentItem, type ContentType, type Term } from '../lib/api';
  import { act, loader, route, setQuery, go, can, confirmAction, fmtDate, plural } from '../lib/state.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import Loadable from '../components/Loadable.svelte';
  import Status from '../components/Status.svelte';
  import Pagination from '../components/Pagination.svelte';

  // The list is the page: filters on one line, then a ruled table of items. Filters live in the URL.
  let { type, title, description = '', nav }: { type: string; title?: string; description?: string; nav?: Snippet } = $props();
  const SIZE = 20;
  const types = loader(() => api.contentTypes.list(), [] as ContentType[]);
  const cats = loader(() => api.categories.list(), [] as Term[]);
  const tags = loader(() => api.tags.list(), [] as Term[]);
  const ct = $derived(types.s.data.find((t) => t.name === type));
  const noun = $derived(ct?.label || type);
  const label = $derived(title ?? noun);

  const status = $derived(route.query.get('status') ?? '');
  const q = $derived(route.query.get('q') ?? '');
  const category = $derived(route.query.get('category') ?? '');
  const tag = $derived(route.query.get('tag') ?? '');
  const page = $derived(Math.max(0, Number(route.query.get('page') ?? 1) - 1));
  const filtered = $derived(!!(status || q || category || tag));

  const L = loader(() => api.content.list({ type, status, q, category, tag, order: 'updated', limit: SIZE, offset: page * SIZE }), { items: [] as ContentItem[], total: 0 }, { lazy: true });
  $effect(() => { void route.query.toString(); L.reload(); });

  let search = $state('');
  $effect(() => { search = q; });

  async function remove(c: ContentItem) {
    if (!(await confirmAction({ title: `Delete “${c.title || 'Untitled'}”?`, body: 'The item and its revision history are removed for good. This cannot be undone.', confirm: 'Delete item', danger: true }))) return;
    if ((await act(() => api.content.remove(c.id), 'Deleted ' + (c.title || 'item'))) !== undefined) L.reload();
  }
  async function toggle(c: ContentItem) {
    const live = c.status === 'published';
    if ((await act(() => (live ? api.content.unpublish(c.id) : api.content.publish(c.id)), live ? 'Moved back to draft' : 'Published')) !== undefined) L.reload();
  }
  const newLabel = $derived('New ' + noun.toLowerCase().replace(/s$/, ''));
</script>

<PageHeader title={label} {description}>
  {#if can('content.create')}<a class="btn btn-primary" href={'#/content/' + type + '/new'}>{newLabel}</a>{/if}
</PageHeader>
{@render nav?.()}

<form class="mb-5 flex flex-wrap items-end gap-3" role="search" aria-label="Filter {noun.toLowerCase()}" onsubmit={(e) => { e.preventDefault(); setQuery({ q: search.trim(), page: undefined }); }}>
  {#if !title && types.s.data.length > 1}
    <div>
      <label class="label-sm mb-1 block" for="f-type">Type</label>
      <select id="f-type" class="control control-sm w-auto" value={type} onchange={(e) => go('/content/' + (e.target as HTMLSelectElement).value)}>
        {#each types.s.data as t (t.name)}<option value={t.name}>{t.label || t.name}</option>{/each}
      </select>
    </div>
  {/if}
  <div>
    <label class="label-sm mb-1 block" for="f-status">Status</label>
    <select id="f-status" class="control control-sm w-auto" value={status} onchange={(e) => setQuery({ status: (e.target as HTMLSelectElement).value, page: undefined })}>
      <option value="">Any status</option><option value="draft">Draft</option><option value="scheduled">Scheduled</option><option value="published">Published</option><option value="archived">Archived</option>
    </select>
  </div>
  {#if cats.s.data.length}
    <div>
      <label class="label-sm mb-1 block" for="f-cat">Category</label>
      <select id="f-cat" class="control control-sm w-auto max-w-[200px]" value={category} onchange={(e) => setQuery({ category: (e.target as HTMLSelectElement).value, page: undefined })}>
        <option value="">Any category</option>{#each cats.s.data as c (c.id)}<option value={c.slug}>{c.name}</option>{/each}
      </select>
    </div>
  {/if}
  {#if tags.s.data.length}
    <div>
      <label class="label-sm mb-1 block" for="f-tag">Tag</label>
      <select id="f-tag" class="control control-sm w-auto max-w-[200px]" value={tag} onchange={(e) => setQuery({ tag: (e.target as HTMLSelectElement).value, page: undefined })}>
        <option value="">Any tag</option>{#each tags.s.data as t (t.id)}<option value={t.slug}>{t.name}</option>{/each}
      </select>
    </div>
  {/if}
  <div class="min-w-[200px] flex-1 sm:max-w-[320px]">
    <label class="label-sm mb-1 block" for="f-q">Search</label>
    <div class="flex gap-2">
      <input id="f-q" type="search" class="control control-sm" placeholder="Title, excerpt or text" bind:value={search} />
      <button class="btn btn-sm">Search</button>
    </div>
  </div>
  {#if filtered}<button type="button" class="btn btn-quiet btn-sm" onclick={() => go(route.path)}>Clear filters</button>{/if}
</form>

<Loadable s={L.s} what={noun.toLowerCase()} onretry={L.reload} empty={!L.s.data.items.length}
  emptyTitle={filtered ? 'Nothing matches these filters.' : `No ${noun.toLowerCase()} yet.`}
  emptyBody={filtered ? 'Change or clear the filters to see more.' : can('content.create') ? `Write the first one and it will be listed here.` : ''}>
  {#snippet emptyAction()}
    {#if filtered}<button type="button" class="btn btn-sm" onclick={() => go(route.path)}>Clear filters</button>
    {:else if can('content.create')}<a class="btn btn-primary btn-sm" href={'#/content/' + type + '/new'}>{newLabel}</a>{/if}
  {/snippet}
  <p class="meta mb-2" aria-live="polite">{plural(L.s.data.total, 'item')}{filtered ? ' match' : ''}</p>
  <table class="ruled stack">
    <thead><tr><th scope="col">Title</th><th scope="col">Status</th><th scope="col">Filed under</th><th scope="col">Last edited</th><th scope="col"><span class="sr-only">Actions</span></th></tr></thead>
    <tbody>
      {#each L.s.data.items as c (c.id)}
        <tr>
          <td class="cell-primary min-w-[220px]" data-label="Title">
            <a href={'#/content/' + type + '/' + c.id} class="font-serif text-[16px] leading-snug font-medium text-ink no-underline hover:underline">{c.title || 'Untitled'}</a>
            <div class="mono mt-0.5 break-all text-muted">/{c.slug}</div>
          </td>
          <td data-label="Status"><Status value={c.status} />{#if c.status === 'scheduled' && c.publish_at}<div class="meta mt-0.5">{fmtDate(c.publish_at)}</div>{/if}</td>
          <td data-label="Filed under" class="max-w-[240px]">
            {#if c.categories.length || c.tags.length}
              {#if c.categories.length}<div>{c.categories.map((x) => x.name).join(', ')}</div>{/if}
              {#if c.tags.length}<div class="text-muted">{c.tags.map((x) => '#' + x.name).join(' ')}</div>{/if}
            {:else}<span class="text-muted">Nothing</span>{/if}
          </td>
          <td data-label="Last edited" class="whitespace-nowrap">{fmtDate(c.updated_at)}{#if c.author_name}<div class="meta">{c.author_name}</div>{/if}</td>
          <td class="cell-actions">
            {#if can('content.publish') && c.status !== 'archived'}
              <button type="button" class="btn btn-quiet btn-sm" onclick={() => toggle(c)} aria-label="{c.status === 'published' ? 'Unpublish' : 'Publish'} {c.title}">{c.status === 'published' ? 'Unpublish' : 'Publish'}</button>
            {/if}
            {#if can('content.delete')}<button type="button" class="btn btn-quiet btn-sm is-danger" onclick={() => remove(c)} aria-label="Delete {c.title}">Delete</button>{/if}
          </td>
        </tr>
      {/each}
    </tbody>
  </table>
  <Pagination {page} size={SIZE} count={L.s.data.items.length} total={L.s.data.total} onpage={(p) => setQuery({ page: p + 1 })} />
</Loadable>
