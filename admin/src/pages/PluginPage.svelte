<script lang="ts">
  import { session, route } from '../lib/state.svelte';
  import PluginMount from '../components/PluginMount.svelte';
  import AutoTable from '../components/AutoTable.svelte';
  import PageHeader from '../components/PageHeader.svelte';

  // route: /plugin/<pluginId>/<path...>
  const parts = $derived(route.path.split('/').filter(Boolean));
  const pid = $derived(parts[1] || '');
  const sub = $derived('/' + parts.slice(2).join('/'));
  const page = $derived(session.registry.pages.find((p) => (p.plugin_id === pid || p.component?.startsWith(pid + ':')) && (p.path === sub || p.path === sub.replace(/^\//, '') || '/' + p.path.replace(/^\//, '') === sub)));
  let loadFailed = $state(false);
  $effect(() => { page?.id; loadFailed = false; });
  const entity = $derived(page?.entity || (page && !page.component ? page.id : ''));
</script>
{#if !page}
  <div class="card text-sm">Unknown plugin page: {route.path}</div>
{:else}
  <PageHeader title={page.title || page.id} sub={'Plugin: ' + pid} />
  {#key page.id}
    {#if page.component && !loadFailed}
      <PluginMount component={page.component.includes(':') ? page.component : pid + ':' + page.component} pluginId={pid} onfail={() => (loadFailed = true)} />
    {:else if entity || page.entity}
      <AutoTable endpoint={`/api/p/${pid}/${entity}`} />
    {:else}
      <div class="card text-sm text-slate-500">This page has no loadable component.</div>
    {/if}
    {#if loadFailed && entity}<AutoTable endpoint={`/api/p/${pid}/${entity}`} />{/if}
  {/key}
{/if}
