<script lang="ts">
  import { api } from '../lib/api';
  import { loader } from '../lib/state.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import DataState from '../components/DataState.svelte';
  let page = $state(0); let action = $state('');
  const size = 50;
  const L = loader(async () => api.audit.list({ limit: size, offset: page * size, action }), { items: [] as any[], total: 0 });
  $effect(() => { page; L.reload(); });
</script>
<PageHeader title="Audit logs"><input class="input !w-48" placeholder="Filter action…" bind:value={action} onchange={() => { page = 0; L.reload(); }} /></PageHeader>
<DataState loading={L.s.loading} error={L.s.error} missing={L.s.missing} empty={!L.s.data.items.length} onretry={L.reload}>
  <div class="card overflow-auto p-0"><table class="w-full"><thead class="border-b bg-slate-50"><tr><th class="th">Time</th><th class="th">User</th><th class="th">Action</th><th class="th">Target</th><th class="th">Details</th></tr></thead>
    <tbody>{#each L.s.data.items as l, i (l.id ?? i)}<tr class="border-b last:border-0 align-top">
      <td class="td whitespace-nowrap">{l.created_at ? new Date(l.created_at).toLocaleString() : ''}</td><td class="td">{l.user_email ?? l.user_id ?? ''}</td><td class="td">{l.action}</td>
      <td class="td">{l.target_type ?? l.entity ?? ''} {l.target_id ?? ''}</td><td class="td text-xs text-slate-500">{l.details || l.metadata ? JSON.stringify(l.details ?? l.metadata) : ''}</td></tr>{/each}</tbody></table></div>
  <div class="mt-3 flex items-center gap-2 text-sm"><button class="btn" disabled={page === 0} onclick={() => page--}>Prev</button><span>Page {page + 1}</span><button class="btn" disabled={L.s.data.items.length < size} onclick={() => page++}>Next</button></div>
</DataState>
