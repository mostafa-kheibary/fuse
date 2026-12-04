<script lang="ts">
  import { api, type ThemeInfo } from '../lib/api';
  import { act, loader } from '../lib/state.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import DataState from '../components/DataState.svelte';
  const L = loader(async () => (await api.themes.list()).items, [] as ThemeInfo[]);
  async function activate(t: ThemeInfo) { if ((await act(() => api.themes.activate(t.id ?? t.name), 'Theme activated')) !== undefined) L.reload(); }
</script>
<PageHeader title="Themes"><a class="btn" href="#/theme-editor">Open theme editor</a></PageHeader>
<DataState loading={L.s.loading} error={L.s.error} missing={L.s.missing} empty={!L.s.data.length} emptyText="No themes installed." onretry={L.reload}>
  <div class="grid gap-4 md:grid-cols-3">{#each L.s.data as t (t.id ?? t.name)}
    <div class="card"><div class="flex items-center justify-between"><div class="font-semibold">{t.name || t.id}</div>{#if t.active}<span class="badge bg-green-100 text-green-800">Active</span>{/if}</div>
      <div class="text-xs text-slate-500">v{t.version ?? '?'}</div><p class="my-2 text-sm">{t.description ?? ''}</p>
      {#if !t.active}<button class="btn btn-primary" onclick={() => activate(t)}>Activate</button>{/if}</div>{/each}</div>
</DataState>
