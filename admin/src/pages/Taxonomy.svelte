<script lang="ts">
  import { api } from '../lib/api';
  import { act, loader } from '../lib/state.svelte';
  import DataState from '../components/DataState.svelte';
  let { kind }: { kind: 'categories' | 'tags' } = $props();
  const A = $derived(api[kind]);
  const L = loader(async () => (await api[kind].list()).items, [] as any[]);
  $effect(() => { kind; L.reload(); });
  let name = $state(''); let slug = $state('');
  async function add() {
    if (!name) return;
    if ((await act(() => A.create({ name, slug: slug || name.toLowerCase().replace(/[^a-z0-9]+/g, '-') }), 'Created')) !== undefined) { name = ''; slug = ''; L.reload(); }
  }
  async function rename(c: any) { const n = prompt('Name', c.name); if (n && (await act(() => A.update(c.id, { ...c, name: n }), 'Updated')) !== undefined) L.reload(); }
  async function remove(c: any) { if (confirm('Delete ' + c.name + '?') && (await act(() => A.remove(c.id), 'Deleted')) !== undefined) L.reload(); }
</script>
<div class="mb-3 flex gap-2"><input class="input !w-48" placeholder="Name" bind:value={name} /><input class="input !w-48" placeholder="Slug (optional)" bind:value={slug} /><button class="btn btn-primary" onclick={add}>Add</button></div>
<DataState loading={L.s.loading} error={L.s.error} missing={L.s.missing} empty={!L.s.data.length} onretry={L.reload}>
  <div class="card divide-y p-0">{#each L.s.data as c (c.id)}<div class="flex items-center justify-between px-3 py-2 text-sm"><span>{c.name} <span class="text-xs text-slate-400">{c.slug}</span></span><span><button class="btn" onclick={() => rename(c)}>Rename</button> <button class="btn" onclick={() => remove(c)}>Delete</button></span></div>{/each}</div>
</DataState>
