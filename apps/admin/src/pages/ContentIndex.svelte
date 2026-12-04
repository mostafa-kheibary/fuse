<script lang="ts">
  import { api, type ContentType } from '../lib/api';
  import { loader, can, plural } from '../lib/state.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import Loadable from '../components/Loadable.svelte';
  // Content is organised by type; this page lists the types with their real counts.
  const L = loader(async () => {
    const types = await api.contentTypes.list();
    return Promise.all(types.map(async (t) => {
      const [all, drafts] = await Promise.all([api.content.list({ type: t.name, limit: 1 }), api.content.list({ type: t.name, status: 'draft', limit: 1 })]);
      return { ...t, total: all.total, drafts: drafts.total };
    }));
  }, [] as (ContentType & { total: number; drafts: number })[]);
</script>
<PageHeader title="Content" description="Everything on the site, organised by content type. Pick a type to see and edit its items.">
  {#if can('content_types.manage')}<a class="btn" href="#/content-types">Manage content types</a>{/if}
</PageHeader>
<Loadable s={L.s} what="content types" onretry={L.reload} empty={!L.s.data.length}
  emptyTitle="There are no content types yet." emptyBody="A content type defines the fields an item has, such as an article or a page.">
  {#snippet emptyAction()}{#if can('content_types.manage')}<a class="btn btn-primary" href="#/content-types">Create a content type</a>{/if}{/snippet}
  <table class="ruled stack">
    <thead><tr><th scope="col">Type</th><th scope="col">Items</th><th scope="col">Drafts</th><th scope="col"><span class="sr-only">Actions</span></th></tr></thead>
    <tbody>
      {#each L.s.data as t (t.name)}
        <tr>
          <td class="cell-primary" data-label="Type"><a href={'#/content/' + t.name} class="font-serif text-[17px] font-medium text-ink no-underline hover:underline">{t.label || t.name}</a> <span class="mono text-muted">{t.name}</span></td>
          <td data-label="Items">{t.total}</td>
          <td data-label="Drafts">{#if t.drafts}<a href={'#/content/' + t.name + '?status=draft'}>{plural(t.drafts, 'draft')}</a>{:else}<span class="text-muted">None</span>{/if}</td>
          <td class="cell-actions">{#if can('content.create')}<a class="btn btn-sm" href={'#/content/' + t.name + '/new'}>New {(t.label || t.name).toLowerCase().replace(/s$/, '')}</a>{/if}</td>
        </tr>
      {/each}
    </tbody>
  </table>
</Loadable>
