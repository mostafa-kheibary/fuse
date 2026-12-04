<script lang="ts">
  import { api } from '../lib/api';
  import { session, loader } from '../lib/state.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import PluginMount from '../components/PluginMount.svelte';

  const stats = loader(async () => {
    const safe = async (f: () => Promise<{ total: number }>) => { try { return (await f()).total; } catch { return null; } };
    return {
      Content: await safe(() => api.content.list({ limit: 1 })),
      Users: await safe(() => api.users.list({ limit: 1 })),
      Media: await safe(() => api.media.list({ limit: 1 })),
      Plugins: await safe(() => api.plugins.list())
    } as Record<string, number | null>;
  }, {} as Record<string, number | null>);
  let wdata = $state<Record<string, any>>({});
  $effect(() => {
    for (const w of session.registry.widgets) {
      if (w.endpoint && wdata[w.id] === undefined) api.get(w.endpoint).then((d) => (wdata[w.id] = d)).catch((e) => (wdata[w.id] = { error: e.message }));
    }
  });
</script>
<PageHeader title="Dashboard" sub={'Welcome, ' + (session.user?.email ?? '')} />
<div class="grid grid-cols-2 gap-4 md:grid-cols-4">
  {#each Object.entries(stats.s.data) as [k, v]}
    <div class="card"><div class="text-xs uppercase text-slate-500">{k}</div><div class="text-2xl font-semibold">{v ?? '—'}</div></div>
  {/each}
</div>
{#if session.registry.widgets.length}
  <h2 class="mb-2 mt-6 font-semibold">Plugin widgets</h2>
  <div class="grid gap-4 md:grid-cols-2">
    {#each session.registry.widgets as w (w.plugin_id + ':' + w.id)}
      <div class="card">
        <div class="mb-2 text-sm font-semibold">{w.title || w.id}</div>
        {#if w.component}
          <PluginMount component={w.component.includes(':') ? w.component : (w.plugin_id ?? '') + ':' + w.component} pluginId={w.plugin_id} />
        {:else if w.value !== undefined}<div class="text-2xl">{w.value}</div>
        {:else if wdata[w.id] !== undefined}<pre class="overflow-auto text-xs">{JSON.stringify(wdata[w.id], null, 2)}</pre>
        {:else}<span class="text-sm text-slate-400">No data</span>{/if}
      </div>
    {/each}
  </div>
{/if}
