<script lang="ts">
  import { api, type Role } from '../lib/api';
  import { act, loader } from '../lib/state.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import DataState from '../components/DataState.svelte';

  const L = loader(async () => (await api.roles.list()).items, [] as Role[]);
  const P = loader(async () => (await api.permissions.list()).items.map((p: any) => (typeof p === 'string' ? { name: p } : p)), [] as { name: string; description?: string }[]);
  let sel = $state<(Role & { _new?: boolean }) | null>(null);
  let filter = $state('');
  function pick(r: Role) { sel = { ...r, permissions: [...(r.permissions || [])] }; }
  const groups = $derived.by(() => {
    const g: Record<string, { name: string; description?: string }[]> = {};
    for (const p of P.s.data) if (p.name.includes(filter)) (g[p.name.split(/[.:]/)[0]] ||= []).push(p);
    return g;
  });
  function toggle(n: string) { if (!sel) return; const a = sel.permissions || []; sel.permissions = a.includes(n) ? a.filter((x) => x !== n) : [...a, n]; }
  async function save() {
    if (!sel) return;
    const r = await act(() => (sel!._new ? api.roles.create({ name: sel!.name, description: sel!.description, permissions: sel!.permissions }) : api.roles.update(sel!.name, { description: sel!.description, permissions: sel!.permissions })), 'Role saved');
    if (r !== undefined) { sel = null; L.reload(); }
  }
  async function remove(r: Role) { if (confirm('Delete role ' + r.name + '?') && (await act(() => api.roles.remove(r.name), 'Deleted')) !== undefined) { sel = null; L.reload(); } }
</script>
<PageHeader title="Roles & permissions"><button class="btn btn-primary" onclick={() => (sel = { name: '', description: '', permissions: [], _new: true })}>New role</button></PageHeader>
<div class="grid gap-4 md:grid-cols-3">
  <div>
    <DataState loading={L.s.loading} error={L.s.error} missing={L.s.missing} empty={!L.s.data.length} onretry={L.reload}>
      <div class="card space-y-1 p-2">{#each L.s.data as r (r.name)}
        <div class="flex items-center justify-between rounded px-2 py-1 hover:bg-slate-100 {sel?.name === r.name ? 'bg-slate-100' : ''}">
          <button class="flex-1 text-left text-sm" onclick={() => pick(r)}>{r.name} <span class="text-xs text-slate-400">({r.permissions?.length ?? 0})</span></button>
          <button class="text-xs text-red-600" onclick={() => remove(r)}>delete</button></div>{/each}</div>
    </DataState>
  </div>
  <div class="md:col-span-2">
    {#if sel}
      <div class="card space-y-3">
        <div class="grid grid-cols-2 gap-3">
          <div><label class="label" for="rn">Name</label><input id="rn" class="input" bind:value={sel.name} disabled={!sel._new} /></div>
          <div><label class="label" for="rd">Description</label><input id="rd" class="input" bind:value={sel.description} /></div>
        </div>
        <input class="input" placeholder="Filter permissions…" bind:value={filter} />
        <DataState loading={P.s.loading} error={P.s.error} missing={P.s.missing} empty={!P.s.data.length} emptyText="No permissions registered.">
          {#each Object.entries(groups) as [g, ps]}
            <div><div class="label">{g}</div><div class="flex flex-wrap gap-2">{#each ps as p}
              <label class="inline-flex items-center gap-1 rounded border px-2 py-1 text-sm" title={p.description}><input type="checkbox" checked={sel.permissions?.includes(p.name)} onchange={() => toggle(p.name)} />{p.name}</label>{/each}</div></div>
          {/each}
        </DataState>
        <div class="flex justify-end gap-2"><button class="btn" onclick={() => (sel = null)}>Cancel</button><button class="btn btn-primary" onclick={save}>Save</button></div>
      </div>
    {:else}<div class="card text-sm text-slate-500">Select a role to edit its permissions.</div>{/if}
  </div>
</div>
