<script lang="ts">
  import { api, type ThemeInfo, type ThemeInstallResult } from '../lib/api';
  import { act, errMsg, loader, notify, confirmAction, plural } from '../lib/state.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import Loadable from '../components/Loadable.svelte';
  import Dialog from '../components/Dialog.svelte';
  import Status from '../components/Status.svelte';
  import Icon from '../components/Icon.svelte';

  // Themes are real separate objects, so they are the one place in the admin shown as cards.
  const L = loader(() => api.themes.list(), { items: [] as ThemeInfo[], active: null as string | null, engine: '' });
  const sorted = $derived([...L.s.data.items].sort((a, b) => Number(b.active) - Number(a.active) || a.name.localeCompare(b.name)));

  let uploading = $state(false);
  let uploadError = $state('');
  let log = $state<{ title: string; ok: boolean; text: string; note: string } | null>(null);
  let busyId = $state('');

  async function install(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    uploading = true; uploadError = '';
    try {
      const r: ThemeInstallResult = await api.themes.install(file);
      const verb = r.upgraded ? 'Upgraded' : 'Installed';
      if (r.built) notify('success', `${verb} ${r.name} ${r.version}`);
      log = {
        title: `${verb} ${r.name}`, ok: r.built, text: r.build_log,
        note: r.built ? (r.active ? 'The theme is built and live on the site.' : 'The theme is built and ready to activate.') : 'The theme is installed, but its build failed, so it cannot be activated yet. Fix the error in the log below and upload it again.'
      };
      L.reload();
    } catch (err) { uploadError = errMsg(err); } finally { uploading = false; }
  }
  async function activate(t: ThemeInfo) {
    busyId = t.id;
    if ((await act(() => api.themes.activate(t.id), `${t.name} is now the active theme`)) !== undefined) L.reload();
    busyId = '';
  }
  async function rebuild(t: ThemeInfo) {
    busyId = t.id;
    try {
      const r = await api.themes.build(t.id);
      log = { title: `Rebuilt ${t.name}`, ok: true, text: r.log, note: 'The build finished without errors.' };
      L.reload();
    } catch (e) { log = { title: `Could not build ${t.name}`, ok: false, text: errMsg(e), note: 'The build failed. Fix the error below, then rebuild or upload the theme again.' }; }
    busyId = '';
  }
  async function remove(t: ThemeInfo) {
    if (!(await confirmAction({ title: `Delete the ${t.name} theme?`, body: 'Its files and its saved theme editor content are removed from the server. This cannot be undone.', confirm: 'Delete theme', danger: true }))) return;
    if ((await act(() => api.themes.remove(t.id), `Deleted ${t.name}`)) !== undefined) L.reload();
  }
  async function clearCache() { await act(() => api.themes.clearCache(), 'Page cache cleared. Pages render fresh on the next visit.'); }
</script>

<PageHeader title="Themes" description="A theme renders the public site. One theme is active at a time; its text and images are edited in the theme editor.">
  <button type="button" class="btn" onclick={clearCache}>Clear page cache</button>
  <label class="btn btn-primary" aria-disabled={uploading}><Icon name="upload" />{uploading ? 'Uploading and building' : 'Upload theme'}<input type="file" accept=".zip,.tar.gz,.tgz" class="sr-only" disabled={uploading} onchange={install} /></label>
</PageHeader>

<p class="meta -mt-2 mb-6">Upload a .zip or .tar.gz with theme.json at its root or inside one folder. Uploading a theme that is already installed upgrades it.</p>

{#if uploadError}
  <div class="mb-6 flex items-start gap-2 rounded-xl border border-danger/30 bg-danger/5 px-4 py-3" role="alert">
    <Icon name="alert" class="mt-[3px] text-danger" />
    <p class="min-w-0 flex-1 whitespace-pre-wrap break-words"><span class="font-semibold text-danger">Upload failed.</span> {uploadError}</p>
    <button type="button" class="btn btn-quiet btn-sm" onclick={() => (uploadError = '')}>Dismiss</button>
  </div>
{/if}

<Loadable s={L.s} what="themes" onretry={L.reload} empty={!L.s.data.items.length}
  emptyTitle="No themes are installed." emptyBody="The public site needs a theme. Upload one as a .zip or .tar.gz, or create one with the cms theme create command.">
  <ul class="grid gap-5 md:grid-cols-2 xl:grid-cols-3">
    {#each sorted as t (t.id)}
      <li class="flex min-w-0 flex-col rounded-xl border bg-sheet p-5 shadow-card {t.active ? 'border-edge' : 'border-rule'}">
        <div class="flex items-start justify-between gap-3">
          <h2 class="min-w-0 font-serif text-section font-medium break-words">{t.name}</h2>
          {#if t.active}<Status value="active" label="Active" />{:else if !t.built}<Status value="unbuilt" />{/if}
        </div>
        <p class="meta mt-0.5"><span class="mono">{t.id}</span> · version {t.version}{t.author ? ' · ' + t.author : ''}</p>
        {#if t.description}<p class="mt-3">{t.description}</p>{/if}
        <p class="meta mt-3">{t.built ? plural(t.pages?.length ?? 0, 'page template') : 'Not built, so it cannot be activated.'}</p>
        <div class="mt-auto flex flex-wrap gap-2 pt-5">
          {#if t.active}
            <a class="btn btn-sm" href="#/theme-editor">Edit content</a>
          {:else}
            <button type="button" class="btn btn-primary btn-sm" disabled={!t.built || busyId === t.id} onclick={() => activate(t)} aria-label="Activate {t.name}">Activate</button>
          {/if}
          <button type="button" class="btn btn-sm" disabled={busyId === t.id} onclick={() => rebuild(t)} aria-label="Rebuild {t.name}">{busyId === t.id ? 'Working' : 'Rebuild'}</button>
          {#if !t.active}<button type="button" class="btn btn-quiet btn-sm is-danger" onclick={() => remove(t)} aria-label="Delete {t.name}">Delete</button>{/if}
        </div>
      </li>
    {/each}
  </ul>
</Loadable>

{#if log}
  <Dialog title={log.title} size="lg" onclose={() => (log = null)}>
    <p class="flex items-start gap-2 {log.ok ? '' : 'text-danger'}"><Icon name={log.ok ? 'check' : 'alert'} class="mt-[3px] {log.ok ? 'text-success' : ''}" />{log.note}</p>
    {#if log.text}
      <h3 class="label-sm mt-4 mb-1">Build log</h3>
      <pre class="max-h-[50dvh] overflow-auto rounded-lg border border-rule bg-hover p-3 mono text-[12.5px] leading-relaxed whitespace-pre-wrap break-words">{log.text}</pre>
    {/if}
    {#snippet footer()}<button type="button" class="btn" onclick={() => (log = null)}>Close</button>{/snippet}
  </Dialog>
{/if}
