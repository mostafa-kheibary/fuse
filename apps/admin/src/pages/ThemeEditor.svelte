<script lang="ts">
  import { onMount } from 'svelte';
  import { api, ApiError, fieldList, type FieldDef } from '../lib/api';
  import { act, errMsg, notify, guardLeave, confirmAction, fmtDate } from '../lib/state.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import StateView from '../components/StateView.svelte';
  import FieldInput from '../components/FieldInput.svelte';
  import Dialog from '../components/Dialog.svelte';
  import Status from '../components/Status.svelte';

  // Edit the active theme's text and images: fields grouped by page, saved as a draft, previewed, then published.
  type EField = FieldDef & { key: string; page: string; group: string };
  type EPage = { id: string; title: string; path: string };

  let loading = $state(true); let error = $state(''); let status = $state(0);
  let themeId = $state('');
  let fields = $state<EField[]>([]);
  let pages = $state<EPage[]>([]);
  let values = $state<Record<string, any>>({});
  let saved = $state('{}');
  let hasDraft = $state(false);
  const dirty = $derived(JSON.stringify(values) !== saved);
  let selPage = $state('');
  let device = $state<'desktop' | 'tablet' | 'phone'>('desktop');
  let nonce = $state(0);
  let busy = $state(false);
  let revOpen = $state(false);
  let revs = $state<{ id: string; message?: string; created_at: string }[] | null>(null);
  let revError = $state('');
  let showPreview = $state(true);

  const widths = { desktop: '100%', tablet: '768px', phone: '390px' };
  const humanize = (s: string) => { const x = s.replace(/[._-]+/g, ' ').trim(); return x.charAt(0).toUpperCase() + x.slice(1); };

  function normalize(d: any) {
    const out: EField[] = []; const pgs: EPage[] = [];
    const push = (f: any, page: string) => {
      const key = f.key ?? f.name; if (!key) return;
      const parts = String(key).split('.');
      out.push({ ...f, key, name: key, label: f.label ?? humanize(parts[parts.length - 1]), type: f.type ?? 'text', page, group: f.group ?? f.section ?? (parts.length > 2 ? parts[1] : '') });
    };
    for (const p of d.pages ?? []) {
      pgs.push({ id: p.id, title: p.id === 'global' ? 'Site-wide' : humanize(p.title ?? p.id), path: p.path ?? '/' });
      for (const f of fieldList(p.fields)) push(f, p.id);
    }
    return { fields: out, pages: pgs };
  }
  const emptyValue = (f: EField) => (f.type === 'boolean' ? false : f.type === 'repeater' || f.type === 'multiselect' ? [] : f.type === 'object' ? {} : f.type === 'number' ? null : '');

  async function load() {
    loading = true; error = '';
    try {
      const [f, v] = await Promise.all([api.themeEditor.fields(), api.themeEditor.values()]);
      themeId = f.theme;
      const n = normalize(f);
      fields = n.fields; pages = n.pages;
      const base: Record<string, any> = {};
      for (const fl of fields) base[fl.key] = v.values[fl.key] ?? fl.default ?? emptyValue(fl);
      values = base; saved = JSON.stringify(base); hasDraft = v.has_draft;
      if (!pages.find((p) => p.id === selPage)) selPage = pages[0]?.id ?? '';
    } catch (e) { error = errMsg(e); status = e instanceof ApiError ? e.status : 0; }
    finally { loading = false; }
  }
  onMount(() => { load(); return guardLeave(() => dirty); });

  const pageFields = $derived(fields.filter((f) => f.page === selPage));
  const groups = $derived([...new Set(pageFields.map((f) => f.group))]);
  const curPage = $derived(pages.find((p) => p.id === selPage));
  const previewUrl = $derived(`${curPage?.path || '/'}${(curPage?.path || '/').includes('?') ? '&' : '?'}preview=draft&_=${nonce}`);

  /** Only send values that differ from an empty default, and never send '' for numbers (the server checks types). */
  function payload() {
    const out: Record<string, any> = {};
    for (const f of fields) { const v = values[f.key]; out[f.key] = f.type === 'number' && (v === '' || v === undefined) ? null : v; }
    return out;
  }
  async function saveDraft() {
    busy = true;
    const r = await act(() => api.themeEditor.saveDraft(payload()), 'Draft saved. The preview shows it; visitors do not see it yet.');
    busy = false;
    if (r !== undefined) { saved = JSON.stringify(values); hasDraft = true; nonce++; }
    return r !== undefined;
  }
  async function publish() {
    if (dirty && !(await saveDraft())) return;
    busy = true;
    const r = await act(() => api.themeEditor.publish(), 'Published. Visitors now see these changes.');
    busy = false;
    if (r !== undefined) { hasDraft = false; nonce++; revs = null; }
  }
  async function discard() {
    if (!(await confirmAction({ title: 'Discard the draft?', body: 'All saved and unsaved draft changes are thrown away and the editor goes back to what is published.', confirm: 'Discard draft', danger: true }))) return;
    if ((await act(() => api.themeEditor.discardDraft(), 'Draft discarded')) !== undefined) { saved = JSON.stringify(values); await load(); nonce++; }
  }
  async function openRevs() {
    revOpen = true; revError = '';
    try { revs = await api.themeEditor.revisions(); } catch (e) { revError = errMsg(e); revs = []; }
  }
  async function restore(r: { id: string; created_at: string }) {
    if (!(await confirmAction({ title: 'Restore this version into the draft?', body: `The content published on ${fmtDate(r.created_at)} becomes the draft. Publish it to make it live again.${dirty ? ' Your unsaved changes are discarded.' : ''}`, confirm: 'Restore into draft' }))) return;
    if ((await act(() => api.themeEditor.restore(r.id), 'Version restored into the draft')) !== undefined) { revOpen = false; saved = JSON.stringify(values); await load(); nonce++; }
  }
</script>

<PageHeader title="Theme editor" description={themeId ? `Text and images of the active theme, ${themeId}.` : 'Text and images of the active theme.'}>
  {#snippet meta()}
    {#if !loading && !error}
      <p class="mt-2 flex flex-wrap items-center gap-x-3 gap-y-1">
        {#if dirty}<span class="text-dense font-medium text-warning" role="status">Unsaved changes</span>
        {:else if hasDraft}<Status value="scheduled" tone="waiting" label="Draft not published yet" />
        {:else}<Status value="published" label="Everything is published" />{/if}
      </p>
    {/if}
  {/snippet}
  {#if !loading && !error}
    <button type="button" class="btn btn-quiet" onclick={openRevs}>Published versions</button>
    {#if hasDraft || dirty}<button type="button" class="btn btn-quiet is-danger" disabled={busy} onclick={discard}>Discard draft</button>{/if}
    <button type="button" class="btn" disabled={busy || !dirty} onclick={saveDraft}>Save draft</button>
    <button type="button" class="btn btn-primary" disabled={busy || (!dirty && !hasDraft)} onclick={publish}>Publish</button>
  {/if}
</PageHeader>

{#if loading}
  <StateView kind="loading" title="Loading the theme fields" />
{:else if error && status === 404}
  <StateView kind="empty" title="No theme is active." body="The theme editor edits the active theme. Activate a theme first.">
    {#snippet action()}<a class="btn btn-primary btn-sm" href="#/themes">Go to themes</a>{/snippet}
  </StateView>
{:else if error}
  <StateView kind={status === 403 ? 'forbidden' : 'error'} title={status === 403 ? 'You do not have permission to edit the theme.' : 'Could not load the theme fields.'} body={error} onretry={status === 403 ? undefined : load} />
{:else if !fields.length}
  <StateView kind="empty" title="This theme has no editable fields." body="Theme authors add fields with cms.field() in the theme source; after a rebuild they appear here." />
{:else}
  <div class="grid gap-8 xl:grid-cols-[200px_minmax(0,400px)_minmax(0,1fr)]">
    <nav aria-label="Theme pages" class="min-w-0">
      <label class="label-sm mb-1 block xl:hidden" for="te-page">Page</label>
      <select id="te-page" class="control xl:hidden" bind:value={selPage}>{#each pages as p (p.id)}<option value={p.id}>{p.title}</option>{/each}</select>
      <ul class="hidden xl:block">
        {#each pages as p (p.id)}
          {@const on = selPage === p.id}
          <li><button type="button" aria-current={on ? 'page' : undefined} class="relative flex min-h-9 w-full items-center rounded-lg px-2 text-left hover:bg-hover {on ? 'font-semibold' : ''}" onclick={() => (selPage = p.id)}>
            {#if on}<span class="absolute top-1.5 bottom-1.5 left-0 w-[2px] bg-accent" aria-hidden="true"></span>{/if}<span class="pl-1">{p.title}</span>
            <span class="ml-auto pl-2 text-dense font-normal text-muted">{fields.filter((f) => f.page === p.id).length}</span>
          </button></li>
        {/each}
      </ul>
    </nav>

    <div class="min-w-0">
      <h2 class="section-title">{curPage?.title}</h2>
      {#each groups as g (g)}
        <fieldset class="mt-5 space-y-5">
          {#if g}<legend class="label-sm mb-3 text-muted">{humanize(g)}</legend>{/if}
          {#each pageFields.filter((f) => f.group === g) as f (f.key)}
            <div><FieldInput def={f} bind:value={values[f.key]} /><p class="mono mt-1 text-[12px] text-muted">{f.key}</p></div>
          {/each}
        </fieldset>
      {/each}
    </div>

    <section aria-labelledby="te-prev" class="min-w-0">
      <div class="section-title flex flex-wrap items-center justify-between gap-2">
        <h2 id="te-prev">Preview</h2>
        <div class="flex flex-wrap items-center gap-1 font-sans">
          <div role="group" aria-label="Preview width" class="flex">
            {#each ['desktop', 'tablet', 'phone'] as d}
              <button type="button" class="btn btn-quiet btn-sm {device === d ? 'font-semibold underline decoration-accent decoration-2 underline-offset-4' : 'text-muted'}" aria-pressed={device === d} onclick={() => (device = d as typeof device)}>{d.charAt(0).toUpperCase() + d.slice(1)}</button>
            {/each}
          </div>
          <button type="button" class="btn btn-sm" onclick={() => nonce++}>Reload preview</button>
          <button type="button" class="btn btn-quiet btn-sm xl:hidden" aria-expanded={showPreview} onclick={() => (showPreview = !showPreview)}>{showPreview ? 'Hide' : 'Show'}</button>
        </div>
      </div>
      <p class="meta mt-2">Shows the last saved draft{dirty ? '. Save the draft to see your latest changes.' : '.'} Page: <span class="mono">{curPage?.path || '/'}</span></p>
      {#if showPreview}
        <div class="mt-3 flex justify-center overflow-auto rounded-xl border border-rule bg-hover p-2">
          <iframe title="Preview of {curPage?.title}" src={previewUrl} class="h-[70dvh] min-h-[420px] max-w-full rounded-lg border border-rule bg-white" style="width: {widths[device]}"></iframe>
        </div>
      {/if}
    </section>
  </div>
{/if}

{#if revOpen}
  <Dialog title="Published versions" description="Each publish keeps a version. Restoring one copies it into the draft." onclose={() => (revOpen = false)}>
    {#if revError}<p class="text-danger" role="alert">{revError}</p>
    {:else if revs === null}<p class="text-muted" role="status">Loading versions</p>
    {:else if !revs.length}<p>Nothing has been published yet. Publish the draft to create the first version.</p>
    {:else}
      <ol>
        {#each revs as r, i (r.id)}
          <li class="flex items-center justify-between gap-3 border-b border-rule py-2.5">
            <span class="min-w-0"><span class="font-medium">{fmtDate(r.created_at)}</span>{#if i === 0}<span class="meta">{' '}(live now)</span>{/if}{#if r.message}<span class="meta block">{r.message}</span>{/if}</span>
            <button type="button" class="btn btn-sm" onclick={() => restore(r)} aria-label="Restore the version from {fmtDate(r.created_at)}">Restore</button>
          </li>
        {/each}
      </ol>
    {/if}
    {#snippet footer()}<button type="button" class="btn" onclick={() => (revOpen = false)}>Close</button>{/snippet}
  </Dialog>
{/if}
