<script lang="ts">
  import { api, type MediaItem } from '../lib/api';
  import { act, loader, notify } from '../lib/state.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import DataState from '../components/DataState.svelte';
  import Modal from '../components/Modal.svelte';
  const L = loader(async () => (await api.media.list()).items, [] as MediaItem[]);
  let sel = $state<MediaItem | null>(null);
  let drag = $state(false);
  const mime = (m: MediaItem) => m.mime_type || m.mime || '';
  const url = (m: MediaItem) => m.url || '/media/' + m.id;
  async function upload(files: FileList | null) {
    if (!files) return;
    for (const f of Array.from(files)) await act(() => api.media.upload(f), 'Uploaded ' + f.name);
    L.reload();
  }
  async function remove(m: MediaItem) { if (confirm('Delete file?') && (await act(() => api.media.remove(m.id), 'Deleted')) !== undefined) { sel = null; L.reload(); } }
  async function saveAlt() { if (sel && (await act(() => api.media.update(sel!.id, { alt: sel!.alt }), 'Saved')) !== undefined) L.reload(); }
</script>
<PageHeader title="Media library"><label class="btn btn-primary">Upload<input type="file" multiple class="hidden" onchange={(e) => upload((e.target as HTMLInputElement).files)} /></label></PageHeader>
<div role="region" aria-label="Drop files" class="rounded-lg border-2 border-dashed p-3 {drag ? 'border-indigo-500 bg-indigo-50' : 'border-transparent'}"
  ondragover={(e) => { e.preventDefault(); drag = true; }} ondragleave={() => (drag = false)} ondrop={(e) => { e.preventDefault(); drag = false; upload(e.dataTransfer?.files ?? null); }}>
  <DataState loading={L.s.loading} error={L.s.error} missing={L.s.missing} empty={!L.s.data.length} emptyText="No media yet. Drop files here to upload." onretry={L.reload}>
    <div class="grid grid-cols-2 gap-3 md:grid-cols-4 lg:grid-cols-6">
      {#each L.s.data as m (m.id)}
        <button class="card overflow-hidden !p-0 text-left hover:ring-2 hover:ring-indigo-500" onclick={() => (sel = { ...m })}>
          {#if mime(m).startsWith('image/')}<img src={url(m)} alt={m.alt || ''} class="h-28 w-full object-cover" />{:else}<div class="flex h-28 items-center justify-center bg-slate-100 text-xs">{mime(m) || 'file'}</div>{/if}
          <div class="truncate px-2 py-1 text-xs">{m.filename || m.name}</div>
        </button>
      {/each}
    </div>
  </DataState>
</div>
{#if sel}
  <Modal title={sel.filename || sel.name || 'Media'} onclose={() => (sel = null)}>
    {#if mime(sel).startsWith('image/')}<img src={url(sel)} alt="" class="mb-3 max-h-64" />{/if}
    <div class="space-y-2 text-sm">
      <div class="flex gap-2"><input class="input" readonly value={url(sel)} /><button class="btn" onclick={() => { navigator.clipboard?.writeText(location.origin + url(sel!)); notify('info', 'URL copied'); }}>Copy</button></div>
      <div class="text-slate-500">{mime(sel)} {sel.size ? '· ' + Math.round(sel.size / 1024) + ' KB' : ''}</div>
      <div><label class="label" for="ma">Alt text</label><input id="ma" class="input" bind:value={sel.alt} /></div>
      <div class="flex justify-between"><button class="btn btn-danger" onclick={() => remove(sel!)}>Delete</button><button class="btn btn-primary" onclick={saveAlt}>Save</button></div>
    </div>
  </Modal>
{/if}
