<script lang="ts">
  import { api, toList } from '../lib/api';
  import { loader } from '../lib/state.svelte';
  import DataState from './DataState.svelte';
  let { endpoint, columns = [] }: { endpoint: string; columns?: string[] } = $props();
  const L = loader(async () => toList<any>(await api.get(endpoint)).items, [] as any[]);
  const cols = $derived(columns.length ? columns : Object.keys(L.s.data[0] || {}).filter((k) => typeof L.s.data[0][k] !== 'object').slice(0, 8));
</script>
<DataState loading={L.s.loading} error={L.s.error} missing={L.s.missing} empty={!L.s.data.length} onretry={L.reload}>
  <div class="card overflow-auto p-0"><table class="w-full">
    <thead class="border-b bg-slate-50"><tr>{#each cols as c}<th class="th">{c}</th>{/each}</tr></thead>
    <tbody>{#each L.s.data as r, i (r.id ?? i)}<tr class="border-b last:border-0">{#each cols as c}<td class="td">{typeof r[c] === 'object' ? JSON.stringify(r[c]) : r[c]}</td>{/each}</tr>{/each}</tbody>
  </table></div>
</DataState>
