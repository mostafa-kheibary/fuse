<script lang="ts">
  import { api, type MediaItem } from '../lib/api';
  import { act, loader, can, notify, errMsg, confirmAction, route, fmtDate, fmtSize, plural } from '../lib/state.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import Loadable from '../components/Loadable.svelte';
  import Dialog from '../components/Dialog.svelte';
  import Field from '../components/Field.svelte';
  import Icon from '../components/Icon.svelte';
  import SubNav from '../components/SubNav.svelte';

  const SIZE = 48;
  const FILTERS = [{ v: '', label: 'All files' }, { v: 'image/', label: 'Images' }, { v: 'video/', label: 'Video' }, { v: 'audio/', label: 'Audio' }, { v: 'application/', label: 'Documents' }];
  const mime = $derived(route.query.get('type') ?? '');
  let pages = $state(1);
  const L = loader(() => api.media.list({ mime: mime || undefined, limit: SIZE * pages }), [] as MediaItem[], { lazy: true });
  $effect(() => { void mime; pages = 1; L.reload(); });
  const more = $derived(L.s.data.length === SIZE * pages);

  // ---- upload: button or drop anywhere on the page
  let drag = $state(0);
  let uploading = $state<{ done: number; total: number } | null>(null);
  async function upload(files: FileList | File[] | null | undefined) {
    const list = Array.from(files ?? []);
    if (!list.length) return;
    uploading = { done: 0, total: list.length };
    let ok = 0;
    for (const f of list) {
      try { await api.media.upload(f); ok++; } catch (e) { notify('error', `${f.name}: ${errMsg(e)}`); }
      uploading.done++;
    }
    uploading = null;
    if (ok) notify('success', `Uploaded ${plural(ok, 'file')}`);
    L.reload();
  }
  const canUpload = can('media.upload');
  function onDrop(e: DragEvent) { e.preventDefault(); drag = 0; if (canUpload) upload(e.dataTransfer?.files); }

  // ---- details dialog
  let sel = $state<MediaItem | null>(null);
  let alt = $state('');
  let saving = $state(false);
  function open(m: MediaItem) { sel = m; alt = m.alt ?? ''; }
  async function saveAlt(e: SubmitEvent) {
    e.preventDefault();
    if (!sel) return;
    saving = true;
    const r = await act(() => api.media.update(sel!.id, alt), 'Alt text saved');
    saving = false;
    if (r) { sel = null; L.reload(); }
  }
  async function remove(m: MediaItem) {
    if (!(await confirmAction({ title: `Delete ${m.original_name}?`, body: 'The file is removed from the server. Pages that still link to it will show a broken image or link.', confirm: 'Delete file', danger: true }))) return;
    if ((await act(() => api.media.remove(m.id), 'Deleted ' + m.original_name)) !== undefined) { sel = null; L.reload(); }
  }
  async function copy(m: MediaItem) {
    try { await navigator.clipboard.writeText(location.origin + m.url); notify('success', 'File URL copied'); }
    catch { notify('error', 'Could not copy. Select the URL field and copy it by hand.'); }
  }
  const isImg = (m: MediaItem) => m.mime.startsWith('image/');
</script>

<svelte:window ondragenter={(e) => { if (canUpload && e.dataTransfer?.types.includes('Files')) drag++; }} ondragleave={() => (drag = Math.max(0, drag - 1))} ondragover={(e) => e.preventDefault()} ondrop={onDrop} />

<PageHeader title="Media" description="Images and files used on the site. Add alt text to images so screen reader users know what they show.">
  {#if canUpload}
    <label class="btn btn-primary"><Icon name="upload" />{uploading ? `Uploading ${uploading.done + 1} of ${uploading.total}` : 'Upload files'}<input type="file" multiple class="sr-only" disabled={!!uploading} onchange={(e) => { const i = e.currentTarget as HTMLInputElement; upload(i.files); i.value = ''; }} /></label>
  {/if}
</PageHeader>

<SubNav label="Filter by file type" items={FILTERS.map((f) => ({ href: '/media' + (f.v ? '?type=' + f.v : ''), label: f.label }))} current={'/media' + (mime ? '?type=' + mime : '')} />
{#if canUpload}<p class="meta -mt-3 mb-5">You can also drop files anywhere on this page.</p>{/if}

{#if drag && canUpload}
  <div class="pointer-events-none fixed inset-0 z-40 flex items-center justify-center bg-paper/90" aria-hidden="true">
    <p class="flex items-center gap-3 border border-dashed border-ink px-8 py-6 font-serif text-section"><Icon name="upload" size={22} />Drop to upload</p>
  </div>
{/if}

<Loadable s={L.s} what="the media library" onretry={L.reload} empty={!L.s.data.length}
  emptyTitle={mime ? 'No files of this type.' : 'The media library is empty.'}
  emptyBody={mime ? 'Choose All files, or upload one of this type.' : canUpload ? 'Upload images or documents, or drop them on this page.' : 'Someone with upload permission can add files.'}>
  {#snippet emptyAction()}
    {#if canUpload && !mime}<label class="btn btn-primary btn-sm"><Icon name="upload" />Upload files<input type="file" multiple class="sr-only" onchange={(e) => upload((e.currentTarget as HTMLInputElement).files)} /></label>{/if}
  {/snippet}
  <ul class="grid grid-cols-2 gap-x-4 gap-y-6 sm:grid-cols-3 lg:grid-cols-4 xl:grid-cols-5">
    {#each L.s.data as m (m.id)}
      <li class="min-w-0">
        <button type="button" class="group block w-full text-left" onclick={() => open(m)} aria-label="Details for {m.original_name}">
          <span class="block overflow-hidden rounded-xl border border-rule bg-sheet group-hover:border-edge">
            {#if isImg(m)}<img src={m.url} alt={m.alt} width="320" height="240" loading="lazy" decoding="async" class="aspect-[4/3] h-auto w-full object-cover" />
            {:else}<span class="flex aspect-[4/3] items-center justify-center mono text-muted">{m.mime.split('/').pop() || 'file'}</span>{/if}
          </span>
          <span class="mt-2 block truncate font-medium group-hover:underline">{m.original_name}</span>
          <span class="meta block">{fmtSize(m.size)}{#if isImg(m) && !m.alt} · <span class="text-warning">No alt text</span>{/if}</span>
        </button>
      </li>
    {/each}
  </ul>
  {#if more}<div class="mt-8"><button type="button" class="btn" onclick={() => { pages++; L.reload(); }}>Show more files</button></div>{/if}
</Loadable>

{#if sel}
  <Dialog title={sel.original_name} size="lg" onclose={() => (sel = null)}>
    <div class="grid gap-6 md:grid-cols-[minmax(0,1fr)_280px]">
      <div class="flex min-h-40 items-center justify-center rounded-xl border border-rule bg-paper">
        {#if isImg(sel)}<img src={sel.url} alt={sel.alt} width="560" height="420" class="max-h-[420px] h-auto w-auto max-w-full object-contain" />
        {:else}<a href={sel.url} target="_blank" rel="noopener" class="p-6">Open {sel.original_name}</a>{/if}
      </div>
      <div class="space-y-5">
        <dl class="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1">
          <dt class="text-muted">Type</dt><dd class="mono break-all">{sel.mime}</dd>
          <dt class="text-muted">Size</dt><dd>{fmtSize(sel.size)}</dd>
          {#if sel.created_at}<dt class="text-muted">Uploaded</dt><dd>{fmtDate(sel.created_at)}</dd>{/if}
        </dl>
        <div>
          <label class="label-sm mb-1 block" for="m-url">File URL</label>
          <div class="flex gap-2"><input id="m-url" class="control control-sm mono" readonly value={sel.url} /><button type="button" class="btn btn-sm" onclick={() => copy(sel!)}>Copy URL</button></div>
        </div>
        {#if canUpload}
          <form id="alt-form" onsubmit={saveAlt}>
            <Field label="Alt text" hint={isImg(sel) ? 'Describe what the image shows. Leave empty only if it is purely decorative.' : 'A short description of the file.'}>
              {#snippet children({ id, describedby })}<textarea {id} aria-describedby={describedby} class="control" rows="3" bind:value={alt}></textarea>{/snippet}
            </Field>
          </form>
        {:else if sel.alt}<p><span class="text-muted">Alt text:</span> {sel.alt}</p>{/if}
      </div>
    </div>
    {#snippet footer()}
      {#if can('media.delete')}<button type="button" class="btn btn-quiet is-danger mr-auto" onclick={() => remove(sel!)}>Delete file</button>{/if}
      <button type="button" class="btn" onclick={() => (sel = null)}>Close</button>
      {#if canUpload}<button type="submit" form="alt-form" class="btn btn-primary" disabled={saving || alt === (sel?.alt ?? '')}>Save alt text</button>{/if}
    {/snippet}
  </Dialog>
{/if}
