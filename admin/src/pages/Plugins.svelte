<script lang="ts">
  import { api, type PluginInfo } from '../lib/api';
  import { act, loader, loadRegistry } from '../lib/state.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import DataState from '../components/DataState.svelte';
  import Modal from '../components/Modal.svelte';
  import FieldInput from '../components/FieldInput.svelte';
  import { fieldList } from '../lib/api';

  const L = loader(async () => (await api.plugins.list()).items, [] as PluginInfo[]);
  const isActive = (p: PluginInfo) => p.active ?? p.enabled ?? ['active', 'enabled', 'running'].includes(String(p.status).toLowerCase());
  let health = $state<Record<string, any>>({});
  let cfg = $state<{ plugin: PluginInfo; values: any; schema: any[] } | null>(null);
  async function toggle(p: PluginInfo) {
    const r = await act(() => (isActive(p) ? api.plugins.deactivate(p.id) : api.plugins.activate(p.id)), isActive(p) ? 'Deactivated' : 'Activated');
    if (r !== undefined) { L.reload(); loadRegistry(); }
  }
  async function check(p: PluginInfo) { health[p.id] = (await act(() => api.plugins.health(p.id))) ?? { status: 'error' }; }
  async function settings(p: PluginInfo) {
    const r: any = await act(() => api.plugins.settings(p.id));
    if (r === undefined) return;
    const schema = fieldList(r.schema ?? r.fields ?? p.settings_schema ?? p.settings?.schema);
    cfg = { plugin: p, values: { ...(r.values ?? r.settings ?? (r.schema ? {} : r)) }, schema };
  }
  async function saveCfg() { if (cfg && (await act(() => api.plugins.saveSettings(cfg!.plugin.id, cfg!.values), 'Settings saved')) !== undefined) cfg = null; }
</script>
<PageHeader title="Plugins" />
<DataState loading={L.s.loading} error={L.s.error} missing={L.s.missing} empty={!L.s.data.length} emptyText="No plugins installed." onretry={L.reload}>
  <div class="card overflow-auto p-0"><table class="w-full"><thead class="border-b bg-slate-50"><tr><th class="th">Plugin</th><th class="th">Version</th><th class="th">Status</th><th class="th">Health</th><th></th></tr></thead>
    <tbody>{#each L.s.data as p (p.id)}<tr class="border-b last:border-0">
      <td class="td"><div class="font-medium">{p.name || p.id}</div><div class="text-xs text-slate-500">{p.description ?? ''}</div></td>
      <td class="td">{p.version ?? ''}</td>
      <td class="td"><span class="badge {isActive(p) ? 'bg-green-100 text-green-800' : ''}">{isActive(p) ? 'active' : 'inactive'}</span></td>
      <td class="td text-xs">{#if health[p.id]}{health[p.id].status ?? health[p.id].ok ?? JSON.stringify(health[p.id])}{:else}<button class="underline" onclick={() => check(p)}>check</button>{/if}</td>
      <td class="td text-right"><button class="btn" onclick={() => settings(p)}>Settings</button> <button class="btn" onclick={() => toggle(p)}>{isActive(p) ? 'Deactivate' : 'Activate'}</button></td></tr>{/each}</tbody></table></div>
</DataState>
{#if cfg}
  <Modal title={'Settings: ' + (cfg.plugin.name || cfg.plugin.id)} onclose={() => (cfg = null)}>
    <div class="space-y-3">
      {#if cfg.schema.length}
        {#each cfg.schema as f (f.name)}<div>{#if f.type !== 'boolean'}<span class="label">{f.label || f.name}</span>{/if}<FieldInput def={f} bind:value={cfg.values[f.name]} /></div>{/each}
      {:else}
        <span class="label">Settings (JSON)</span>
        <textarea class="input font-mono" rows="10" value={JSON.stringify(cfg.values, null, 2)} oninput={(e) => { try { cfg!.values = JSON.parse((e.target as HTMLTextAreaElement).value); } catch { /* wait for valid */ } }}></textarea>
      {/if}
      <div class="flex justify-end gap-2"><button class="btn" onclick={() => (cfg = null)}>Cancel</button><button class="btn btn-primary" onclick={saveCfg}>Save</button></div>
    </div>
  </Modal>
{/if}
