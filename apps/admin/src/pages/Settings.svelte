<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '../lib/api';
  import { loader, can, notify, errMsg, session, guardLeave } from '../lib/state.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import Loadable from '../components/Loadable.svelte';
  import Field from '../components/Field.svelte';
  import Switch from '../components/Switch.svelte';
  import FieldInput from '../components/FieldInput.svelte';

  // Site-wide key/value settings. Known core keys get labels; plugin keys use the labels the plugin registered.
  const KNOWN: Record<string, { label: string; hint?: string }> = {
    'site.title': { label: 'Site title', hint: 'Shown in the browser tab and by most themes in the header.' },
    'site.description': { label: 'Site description', hint: 'A one-line summary themes can use for search results and link previews.' },
    'auth.allow_registration': { label: 'Allow people to create accounts', hint: 'New accounts get the subscriber role and cannot open this admin.' }
  };
  let vals = $state<Record<string, any>>({});
  let orig = $state('{}');
  const L = loader(async () => { const d = await api.settings.get(); vals = { ...d }; orig = JSON.stringify(vals); return d; }, {} as Record<string, any>);
  const write = can('settings.write');
  const dirty = $derived(JSON.stringify(vals) !== orig);
  onMount(() => guardLeave(() => dirty));

  const pluginDefs = $derived(Object.fromEntries(session.registry.settings.map((s) => [s.key.startsWith(s.plugin + '.') ? s.key : `${s.plugin}.${s.key}`, s])));
  const sections = $derived.by(() => {
    const out: Record<string, string[]> = {};
    for (const k of Object.keys(vals).sort()) {
      const prefix = k.includes('.') ? k.split('.')[0] : 'other';
      (out[prefix] ||= []).push(k);
    }
    const name = (p: string) => (p === 'site' ? 'Site' : p === 'auth' ? 'Accounts and sign-in' : p === 'other' ? 'Other' : session.registry.settings.some((s) => s.plugin === p) ? `Plugin: ${p}` : p.charAt(0).toUpperCase() + p.slice(1));
    const order = (p: string) => (p === 'site' ? 0 : p === 'auth' ? 1 : 2);
    return Object.entries(out).sort((a, b) => order(a[0]) - order(b[0]) || a[0].localeCompare(b[0])).map(([p, keys]) => ({ id: p, title: name(p), keys }));
  });
  const isObj = (v: any) => v !== null && typeof v === 'object';
  let jsonErr = $state<Record<string, string>>({});
  let busy = $state(false);
  let error = $state('');

  async function save(e: SubmitEvent) {
    e.preventDefault();
    if (Object.values(jsonErr).some(Boolean)) { error = 'Fix the JSON errors before saving.'; return; }
    const before = JSON.parse(orig);
    const changed: Record<string, any> = {};
    for (const k of Object.keys(vals)) if (JSON.stringify(vals[k]) !== JSON.stringify(before[k])) changed[k] = vals[k];
    busy = true; error = '';
    try { const d = await api.settings.update(changed); vals = { ...d }; orig = JSON.stringify(vals); notify('success', `Saved ${Object.keys(changed).length === 1 ? 'the setting' : Object.keys(changed).length + ' settings'}`); }
    catch (err) { error = errMsg(err); } finally { busy = false; }
  }

  let nk = $state(''); let nkErr = $state('');
  function addKey() {
    nkErr = '';
    const k = nk.trim();
    if (!/^[a-z0-9_]+(\.[a-z0-9_]+)+$/.test(k)) { nkErr = 'Use a dotted lowercase key, for example site.footer_text.'; return; }
    if (k in vals) { nkErr = 'That setting already exists.'; return; }
    vals[k] = ''; nk = '';
  }
</script>

<PageHeader title="Settings" description={write ? 'Site-wide options. Changes apply after you save.' : 'Site-wide options. You can view them; changing them needs the settings.write permission.'}>
  {#if write}<button type="submit" form="settings-form" class="btn btn-primary" disabled={busy || !dirty}>{busy ? 'Saving' : 'Save settings'}</button>{/if}
</PageHeader>

<Loadable s={L.s} what="settings" onretry={L.reload}>
  <form id="settings-form" class="max-w-[720px] space-y-6" onsubmit={save}>
    {#each sections as sec (sec.id)}
      <section class="card card-pad" aria-labelledby={'s-' + sec.id}>
        <h2 id={'s-' + sec.id} class="section-title">{sec.title}</h2>
        <div class="mt-4 space-y-5">
          {#each sec.keys as k (k)}
            {@const known = KNOWN[k]}
            {@const pd = pluginDefs[k]}
            {#if pd}
              <div><FieldInput def={{ ...pd, name: k, label: pd.label ?? k, type: pd.type ?? (typeof vals[k] === 'boolean' ? 'boolean' : 'text') }} bind:value={vals[k]} /><p class="mono mt-1 text-[12px] text-muted">{k}</p></div>
            {:else if typeof vals[k] === 'boolean'}
              <Switch label={known?.label ?? k} hint={known?.hint ?? ''} bind:checked={vals[k]} disabled={!write} />
            {:else if isObj(vals[k])}
              <Field label={known?.label ?? k} hint="JSON value." error={jsonErr[k]}>
                {#snippet children({ id, describedby, invalid })}
                  <textarea {id} aria-describedby={describedby} aria-invalid={invalid} class="control font-mono !text-[14px]" rows="4" disabled={!write} value={JSON.stringify(vals[k], null, 2)}
                    oninput={(e) => { try { vals[k] = JSON.parse((e.target as HTMLTextAreaElement).value); jsonErr[k] = ''; } catch { jsonErr[k] = 'This is not valid JSON yet.'; } }}></textarea>
                {/snippet}
              </Field>
            {:else}
              <Field label={known?.label ?? k} hint={known ? known.hint : undefined}>
                {#snippet children({ id, describedby })}
                  {#if typeof vals[k] === 'number'}<input {id} aria-describedby={describedby} type="number" class="control max-w-[220px]" bind:value={vals[k]} disabled={!write} />
                  {:else}<input {id} aria-describedby={describedby} class="control" bind:value={vals[k]} disabled={!write} />{/if}
                {/snippet}
              </Field>
              {#if !known}<p class="mono -mt-4 text-[12px] text-muted">{k}</p>{/if}
            {/if}
          {/each}
        </div>
      </section>
    {/each}
    {#if error}<p class="field-error" role="alert">{error}</p>{/if}
  </form>

  {#if write}
    <section aria-labelledby="s-add" class="card card-pad mt-8 max-w-[720px]">
      <h2 id="s-add" class="section-title">Add a setting</h2>
      <p class="meta mt-2">For values a theme or plugin reads that do not appear above. The new setting is saved with the others.</p>
      <div class="mt-3 flex flex-wrap items-start gap-2">
        <div class="min-w-[240px] flex-1">
          <label class="sr-only" for="new-key">New setting key</label>
          <input id="new-key" class="control mono" placeholder="site.footer_text" bind:value={nk} aria-invalid={!!nkErr} aria-describedby={nkErr ? 'nk-e' : undefined} onkeydown={(e) => { if (e.key === 'Enter') { e.preventDefault(); addKey(); } }} />
          {#if nkErr}<p id="nk-e" class="field-error">{nkErr}</p>{/if}
        </div>
        <button type="button" class="btn" onclick={addKey}>Add setting</button>
      </div>
    </section>
  {/if}
</Loadable>
