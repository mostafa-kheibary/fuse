<script lang="ts">
  import { api, type MediaItem } from '../lib/api';
  import { act, loader, can } from '../lib/state.svelte';
  import Dialog from './Dialog.svelte';
  import Loadable from './Loadable.svelte';
  // Choose a file from the media library (or upload one) for a media/image field.
  let { onselect, onclose, kind = '' }: { onselect: (m: MediaItem) => void; onclose: () => void; kind?: string } = $props();
  // svelte-ignore state_referenced_locally
  const L = loader(() => api.media.list({ mime: kind || undefined, limit: 100 }), [] as MediaItem[]);
  let busy = $state(false);
  async function upload(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const f = input.files?.[0];
    input.value = '';
    if (!f) return;
    busy = true;
    const m = await act(() => api.media.upload(f), 'Uploaded ' + f.name);
    busy = false;
    if (m) { onselect(m); onclose(); }
  }
</script>
<Dialog title="Choose a file" description={kind === 'image/' ? 'Showing images only.' : kind === 'video/' ? 'Showing videos only.' : ''} size="lg" {onclose}>
  {#if can('media.upload')}
    <div class="mb-4">
      <label class="btn">{busy ? 'Uploading' : 'Upload a new file'}<input type="file" class="sr-only" accept={kind ? kind + '*' : undefined} disabled={busy} onchange={upload} /></label>
    </div>
  {/if}
  <Loadable s={L.s} what="the media library" onretry={L.reload} compact empty={!L.s.data.length}
    emptyTitle="No files here yet." emptyBody={can('media.upload') ? 'Upload a file to use it in this field.' : 'Ask someone with upload permission to add files.'}>
    <ul class="grid grid-cols-2 gap-3 sm:grid-cols-4">
      {#each L.s.data as m (m.id)}
        <li>
          <button type="button" class="group block w-full overflow-hidden rounded-xl border border-rule bg-paper text-left hover:border-edge" onclick={() => { onselect(m); onclose(); }}>
            {#if m.mime.startsWith('image/')}
              <img src={m.url} alt={m.alt} width="200" height="150" loading="lazy" class="aspect-[4/3] h-auto w-full object-cover" />
            {:else}
              <span class="flex aspect-[4/3] items-center justify-center mono text-muted">{m.mime || 'file'}</span>
            {/if}
            <span class="block truncate border-t border-rule px-2 py-1.5 text-dense group-hover:underline">{m.original_name}</span>
          </button>
        </li>
      {/each}
    </ul>
  </Loadable>
</Dialog>
