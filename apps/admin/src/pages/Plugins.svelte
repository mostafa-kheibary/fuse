<script lang="ts">
  import { api, type PluginInfo, type SettingEntry } from '../lib/api';
  import { act, errMsg, loader, loadRegistry, notify, session, can, ask, fmtDate, plural } from '../lib/state.svelte';
  import { CAPABILITIES } from '../lib/format';
  import PageHeader from '../components/PageHeader.svelte';
  import Loadable from '../components/Loadable.svelte';
  import Dialog from '../components/Dialog.svelte';
  import Status from '../components/Status.svelte';
  import FieldInput from '../components/FieldInput.svelte';
  import Icon from '../components/Icon.svelte';

  const L = loader(() => api.plugins.list(), [] as PluginInfo[]);
  const sorted = $derived([...L.s.data].sort((a, b) => Number(b.active) - Number(a.active) || a.name.localeCompare(b.name)));
  const healthBad = (p: PluginInfo) => p.active && (['degraded', 'failing', 'failed'].includes(p.health?.status) || p.health?.consecutive_errors > 0);
  let busyId = $state('');
  const refresh = () => { L.reload(); loadRegistry(); };

  // ---- upload
  let uploading = $state(false);
  let uploadError = $state('');
  async function install(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    uploading = true; uploadError = '';
    try {
      const r = await api.plugins.install(file);
      notify('success', `${r.upgraded ? 'Upgraded' : 'Installed'} ${r.name || r.id} ${r.version ?? ''}.${r.active ? '' : ' Activate it to turn it on.'}`);
      refresh();
    } catch (err) { uploadError = errMsg(err); } finally { uploading = false; }
  }
  async function rescan() { if ((await act(() => api.plugins.rescan(), 'Plugin folder scanned')) !== undefined) refresh(); }

  // ---- activate: the plugin asks for capabilities; the operator grants them
  let activating = $state<{ p: PluginInfo; grant: string[] } | null>(null);
  function startActivate(p: PluginInfo) { activating = { p, grant: [...(p.granted_permissions?.length ? p.granted_permissions : p.permissions)] }; }
  async function doActivate() {
    if (!activating) return;
    const { p, grant } = activating;
    busyId = p.id;
    const r = await act(() => api.plugins.activate(p.id, grant), `${p.name} is active`);
    busyId = '';
    if (r !== undefined) { activating = null; refresh(); }
  }
  async function deactivate(p: PluginInfo) {
    busyId = p.id;
    if ((await act(() => api.plugins.deactivate(p.id), `${p.name} is deactivated. Its data is kept.`)) !== undefined) refresh();
    busyId = '';
  }
  async function uninstall(p: PluginInfo) {
    const r = await ask({
      title: `Uninstall ${p.name}?`,
      body: 'The plugin is deactivated and its files are deleted from the server. Its database tables and settings are kept unless you also delete them.',
      check: 'Also delete its data (database tables and settings). This cannot be undone.',
      confirm: 'Uninstall plugin', danger: true
    });
    if (!r.ok) return;
    if ((await act(() => api.plugins.uninstall(p.id, r.checked), `Uninstalled ${p.name}${r.checked ? ' and deleted its data' : ''}`)) !== undefined) refresh();
  }

  // ---- settings registered by the plugin (cms.settings.register), stored in the core settings table as "<id>.<key>"
  const settingsFor = (id: string) => session.registry.settings.filter((s) => s.plugin === id);
  let cfg = $state<{ p: PluginInfo; defs: SettingEntry[]; values: Record<string, any> } | null>(null);
  let cfgError = $state('');
  const fullKey = (pid: string, k: string) => (k.startsWith(pid + '.') ? k : `${pid}.${k}`);
  async function openSettings(p: PluginInfo) {
    cfgError = '';
    try {
      const all = await api.settings.get();
      const defs = settingsFor(p.id);
      const values: Record<string, any> = {};
      for (const d of defs) values[d.key] = all[fullKey(p.id, d.key)] ?? d.default ?? (d.type === 'boolean' ? false : '');
      cfg = { p, defs, values };
    } catch (e) { notify('error', errMsg(e)); }
  }
  async function saveSettings(e: SubmitEvent) {
    e.preventDefault();
    if (!cfg) return;
    const body: Record<string, any> = {};
    for (const d of cfg.defs) body[fullKey(cfg.p.id, d.key)] = cfg.values[d.key];
    try { await api.settings.update(body); notify('success', `Saved settings for ${cfg.p.name}`); cfg = null; }
    catch (err) { cfgError = errMsg(err); }
  }
</script>

<PageHeader title="Plugins" description="Plugins add features to the site and to this admin. Each one only gets the capabilities you grant when you activate it.">
  <button type="button" class="btn" onclick={rescan}>Rescan plugin folder</button>
  <label class="btn btn-primary" aria-disabled={uploading}><Icon name="upload" />{uploading ? 'Uploading' : 'Upload plugin'}<input type="file" accept=".zip,.tar.gz,.tgz" class="sr-only" disabled={uploading} onchange={install} /></label>
</PageHeader>
<p class="meta -mt-2 mb-6">Upload a .zip or .tar.gz with plugin.json at its root or inside one folder. Uploading a plugin that is already installed upgrades it and keeps its data.</p>

{#if uploadError}
  <div class="mb-6 flex items-start gap-2 rounded-xl border border-danger/30 bg-danger/5 px-4 py-3" role="alert">
    <Icon name="alert" class="mt-[3px] text-danger" />
    <p class="min-w-0 flex-1 whitespace-pre-wrap break-words"><span class="font-semibold text-danger">Upload failed.</span> {uploadError}</p>
    <button type="button" class="btn btn-quiet btn-sm" onclick={() => (uploadError = '')}>Dismiss</button>
  </div>
{/if}

<Loadable s={L.s} what="plugins" onretry={L.reload} empty={!L.s.data.length}
  emptyTitle="No plugins are installed." emptyBody="Upload a plugin archive, or create one with cms plugin create and install it with cms plugin install.">
  <ul class="card divide-y divide-rule">
    {#each sorted as p (p.id)}
      <li class="grid gap-x-8 gap-y-3 px-6 py-5 md:grid-cols-[minmax(0,1fr)_auto]">
        <div class="min-w-0">
          <div class="flex flex-wrap items-baseline gap-x-3 gap-y-1">
            <h2 class="font-serif text-section font-medium">{p.name}</h2>
            <span class="meta"><span class="mono">{p.id}</span> · version {p.version}</span>
          </div>
          {#if p.description}<p class="mt-1 max-w-[70ch]">{p.description}</p>{/if}
          <p class="mt-2 flex flex-wrap items-center gap-x-4 gap-y-1">
            <Status value={p.status} />
            {#if p.active}<Status value={healthBad(p) ? (p.health.status === 'ok' ? 'degraded' : p.health.status) : 'ok'} label={healthBad(p) ? `${p.health.status === 'ok' ? 'Recent errors' : p.health.status.charAt(0).toUpperCase() + p.health.status.slice(1)}, ${plural(p.health.error_count, 'error')}` : 'No errors'} />{/if}
            {#if p.active}<span class="meta">{plural(p.routes, 'route')}, {plural(p.jobs, 'job')}</span>{/if}
          </p>
          {#if healthBad(p) && p.health.last_error}
            <p class="mt-2 max-w-[80ch] break-words text-dense"><span class="font-semibold text-danger">Last error</span>{p.health.last_error_at ? ` (${fmtDate(p.health.last_error_at)})` : ''}: <span class="mono">{p.health.last_error}</span></p>
          {/if}
          {#if p.permissions?.length}
            <details class="mt-2 text-dense">
              <summary class="inline-flex min-h-8 items-center gap-1 text-muted hover:text-ink"><Icon name="chevron" size={12} class="chev" />Capabilities: {p.active ? `${p.granted_permissions.length} of ${p.permissions.length} granted` : `asks for ${p.permissions.length}`}</summary>
              <ul class="mt-1 space-y-0.5 pl-4">
                {#each p.permissions as c (c)}
                  <li><span class="mono">{c}</span> <span class="text-muted">{CAPABILITIES[c] ?? ''}</span>{#if p.active && !p.granted_permissions.includes(c)} <span class="font-medium">(not granted)</span>{/if}</li>
                {/each}
              </ul>
            </details>
          {/if}
          {#if p.dependencies?.length}<p class="meta mt-1">Needs {p.dependencies.join(', ')}</p>{/if}
        </div>
        <div class="flex flex-wrap items-start gap-2 md:justify-end">
          {#if p.active}
            {#if settingsFor(p.id).length && can('settings.write')}<button type="button" class="btn btn-sm" onclick={() => openSettings(p)} aria-label="Settings for {p.name}">Settings</button>{/if}
            <button type="button" class="btn btn-sm" disabled={busyId === p.id} onclick={() => deactivate(p)} aria-label="Deactivate {p.name}">Deactivate</button>
          {:else}
            <button type="button" class="btn btn-primary btn-sm" disabled={busyId === p.id} onclick={() => startActivate(p)} aria-label="Activate {p.name}">Activate</button>
          {/if}
          <button type="button" class="btn btn-quiet btn-sm is-danger" onclick={() => uninstall(p)} aria-label="Uninstall {p.name}">Uninstall</button>
        </div>
      </li>
    {/each}
  </ul>
</Loadable>

{#if activating}
  <Dialog title="Activate {activating.p.name}" size="md" onclose={() => (activating = null)}
    description={activating.p.permissions.length ? 'The plugin asks for these capabilities. Untick any you do not want to grant; the plugin may not work fully without them.' : 'This plugin asks for no extra capabilities.'}>
    {#if activating.p.permissions.length}
      <fieldset>
        <legend class="sr-only">Capabilities to grant</legend>
        <ul class="space-y-2">
          {#each activating.p.permissions as c (c)}
            <li><label class="flex items-start gap-3"><input type="checkbox" class="mt-0.5" value={c} bind:group={activating.grant} /><span><span class="mono">{c}</span><span class="block text-muted">{CAPABILITIES[c] ?? 'Capability defined by the plugin system'}</span></span></label></li>
          {/each}
        </ul>
      </fieldset>
    {/if}
    {#snippet footer()}
      <button type="button" class="btn" onclick={() => (activating = null)}>Cancel</button>
      <button type="button" class="btn btn-primary" disabled={busyId === activating?.p.id} onclick={doActivate}>Activate plugin</button>
    {/snippet}
  </Dialog>
{/if}

{#if cfg}
  <Dialog title="Settings for {cfg.p.name}" dismissable={false} onclose={() => (cfg = null)}>
    <form id="cfg-form" class="space-y-5" onsubmit={saveSettings}>
      {#each cfg.defs as d (d.key)}<FieldInput def={{ ...d, name: d.key, type: d.type ?? 'text' }} bind:value={cfg.values[d.key]} />{/each}
      {#if cfgError}<p class="field-error" role="alert">{cfgError}</p>{/if}
    </form>
    {#snippet footer()}
      <button type="button" class="btn" onclick={() => (cfg = null)}>Cancel</button>
      <button type="submit" form="cfg-form" class="btn btn-primary">Save settings</button>
    {/snippet}
  </Dialog>
{/if}

<style>
  details[open] :global(.chev) { transform: rotate(90deg); }
  summary { list-style: none; }
  summary::-webkit-details-marker { display: none; }
</style>
