<script lang="ts">
  import { api, toList } from '../lib/api';
  import { session, route, loader } from '../lib/state.svelte';
  import PluginMount from '../components/PluginMount.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import StateView from '../components/StateView.svelte';
  import Loadable from '../components/Loadable.svelte';

  // route: /plugin/<pluginId>/<path...>; the page comes from cms.admin.register_page.
  const parts = route.path.split('/').filter(Boolean);
  const pid = parts[1] || '';
  const sub = '/' + parts.slice(2).join('/');
  const norm = (p: string) => '/' + p.replace(/^\//, '');
  const page = session.registry.pages.find((p) => (p.plugin === pid || p.component?.startsWith(pid + ':')) && norm(p.path) === sub);
  let loadFailed = $state(false);
  const entity = page?.entity || (page && !page.component ? page.id : '');
  // Fallback for entity pages without a component: show the rows the plugin's API returns.
  const rows = loader(async () => toList<any>(await api.get(`/api/p/${pid}/${entity}`)).items, [] as any[], { lazy: true });
  $effect(() => { if (entity && (!page?.component || loadFailed)) rows.reload(); });
  const cols = $derived(Object.keys(rows.s.data[0] ?? {}).filter((k) => typeof rows.s.data[0][k] !== 'object').slice(0, 7));
</script>
{#if !page}
  <PageHeader title="Plugin page not found" />
  <StateView kind="empty" title="No active plugin has a page at {route.path}." body="The plugin may have been deactivated or uninstalled.">
    {#snippet action()}<a class="btn btn-sm" href="#/plugins">Open plugins</a>{/snippet}
  </StateView>
{:else}
  <PageHeader title={page.title || page.id} description="Added by the {pid} plugin." />
  {#if page.component && !loadFailed}
    <div class="plugin-surface"><PluginMount component={page.component.includes(':') ? page.component : pid + ':' + page.component} pluginId={pid} onfail={() => (loadFailed = true)} /></div>
  {:else if entity}
    <Loadable s={rows.s} what="this plugin's data" onretry={rows.reload} empty={!rows.s.data.length} emptyTitle="No records yet." emptyBody="Records the plugin stores appear here.">
      <div class="overflow-x-auto">
        <table class="ruled">
          <thead><tr>{#each cols as c}<th scope="col">{c}</th>{/each}</tr></thead>
          <tbody>{#each rows.s.data as r, i (r.id ?? i)}<tr>{#each cols as c}<td class="break-words">{r[c]}</td>{/each}</tr>{/each}</tbody>
        </table>
      </div>
    </Loadable>
  {:else}
    <StateView kind="error" title="This plugin page has nothing to show." body="It names no component and no entity. The plugin author needs to set component in register_page." />
  {/if}
{/if}
<style>
  /* Plugin screens bring their own markup; give their bare elements the admin's type and controls. */
  .plugin-surface :global(h1) { font: 500 18px/1.3 var(--font-serif); margin: 0 0 12px; }
  .plugin-surface :global(input:not([type="checkbox"]):not([type="radio"])), .plugin-surface :global(textarea), .plugin-surface :global(select) {
    min-height: 38px; padding: 7px 10px; border: 1px solid var(--edge); border-radius: 4px; background: var(--sheet); color: var(--ink); font-size: 15px;
  }
  .plugin-surface :global(button) { min-height: 36px; padding: 0 14px; border: 1px solid var(--edge); border-radius: 4px; background: var(--sheet); color: var(--ink); font-weight: 500; }
  .plugin-surface :global(button:hover) { background: var(--hover); }
  .plugin-surface :global(form) { display: flex; flex-wrap: wrap; gap: 8px; margin-bottom: 12px; }
  .plugin-surface :global(ul) { list-style: none; padding: 0; }
  .plugin-surface :global(li) { padding: 8px 0; border-bottom: 1px solid var(--rule); }
</style>
