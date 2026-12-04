<script lang="ts">
  import { api } from '../lib/api';
  import { act, loader } from '../lib/state.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import DataState from '../components/DataState.svelte';
  let vals = $state<Record<string, any>>({});
  const L = loader(async () => { const d: any = await api.settings.get(); const s = d?.settings ?? d?.data ?? d ?? {}; vals = Array.isArray(s) ? Object.fromEntries(s.map((x: any) => [x.key, x.value])) : { ...s }; return s; }, {} as any);
  let nk = $state('');
  const isObj = (v: any) => v !== null && typeof v === 'object';
  async function save() { await act(() => api.settings.update(vals), 'Settings saved'); }
</script>
<PageHeader title="Settings"><button class="btn btn-primary" onclick={save}>Save</button></PageHeader>
<DataState loading={L.s.loading} error={L.s.error} missing={L.s.missing} onretry={L.reload}>
  <div class="card max-w-2xl space-y-3">
    {#each Object.keys(vals) as k (k)}
      <div><label class="label" for={'s' + k}>{k}</label>
        {#if typeof vals[k] === 'boolean'}<input id={'s' + k} type="checkbox" bind:checked={vals[k]} />
        {:else if isObj(vals[k])}<textarea id={'s' + k} class="input font-mono" rows="4" value={JSON.stringify(vals[k], null, 2)} oninput={(e) => { try { vals[k] = JSON.parse((e.target as HTMLTextAreaElement).value); } catch { /* ignore */ } }}></textarea>
        {:else}<input id={'s' + k} class="input" bind:value={vals[k]} />{/if}
      </div>
    {/each}
    <div class="flex gap-2 border-t pt-3"><input class="input" placeholder="New setting key" bind:value={nk} /><button class="btn" onclick={() => { if (nk && !(nk in vals)) { vals[nk] = ''; nk = ''; } }}>Add</button></div>
  </div>
</DataState>
