<script lang="ts">
  import { api, type MediaItem } from '../lib/api';
  import { act, errMsg } from '../lib/state.svelte';
  import Modal from './Modal.svelte';
  let { onselect, onclose, kind = '' }: { onselect: (m: MediaItem) => void; onclose: () => void; kind?: string } = $props();
  let items = $state<MediaItem[]>([]);
  let loading = $state(true);
  let error = $state('');
  async function load() {
    loading = true; error = '';
    try { items = (await api.media.list()).items; } catch (e) { error = errMsg(e); } finally { loading = false; }
  }
  load();
  const mime = (m: MediaItem) => m.mime_type || m.mime || '';
  const shown = $derived(items.filter((m) => !kind || mime(m).startsWith(kind)));
  async function upload(e: Event) {
    const f = (e.target as HTMLInputElement).files?.[0];
    if (!f) return;
    await act(() => api.media.upload(f), 'Uploaded');
    load();
  }
</script>
<Modal title="Select media" {onclose} wide>
  <div class="mb-3"><input type="file" onchange={upload} class="text-sm" /></div>
  {#if loading}<p class="text-sm text-slate-500">Loading…</p>{:else if error}<p class="text-sm text-red-700">{error}</p>
  {:else if !shown.length}<p class="text-sm text-slate-500">No media.</p>{/if}
  <div class="grid grid-cols-3 gap-3 md:grid-cols-5">
    {#each shown as m (m.id)}
      <button class="overflow-hidden rounded border text-left hover:ring-2 hover:ring-indigo-500" onclick={() => { onselect(m); onclose(); }}>
        {#if mime(m).startsWith('image/')}<img src={m.url || '/media/' + m.id} alt={m.alt || ''} class="h-24 w-full object-cover" />{:else}<div class="flex h-24 items-center justify-center bg-slate-100 text-xs">{mime(m) || 'file'}</div>{/if}
        <div class="truncate px-1 py-0.5 text-xs">{m.filename || m.name}</div>
      </button>
    {/each}
  </div>
</Modal>
