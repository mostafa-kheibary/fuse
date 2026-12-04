<script lang="ts">
  import { api, fieldList, type FieldDef } from '../lib/api';
  import { act, errMsg, notify } from '../lib/state.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import DataState from '../components/DataState.svelte';
  import FieldInput from '../components/FieldInput.svelte';

  type EField = FieldDef & { key: string; page: string; group: string };
  type EPage = { id: string; title: string; path: string };

  let loading = $state(true); let error = $state(''); let missing = $state(false);
  let fields = $state<EField[]>([]);
  let pages = $state<EPage[]>([]);
  let values = $state<Record<string, any>>({});
  let dirty = $state(false);
  let selPage = $state(''); let selGroup = $state('');
  let device = $state<'desktop' | 'tablet' | 'mobile'>('desktop');
  let revs = $state<any[]>([]); let showRevs = $state(false);
  let nonce = $state(0);
  let busy = $state(false);

  const widths = { desktop: '100%', tablet: '768px', mobile: '375px' };
  const humanize = (s: string) => s.replace(/[._-]+/g, ' ').replace(/\b\w/g, (c) => c.toUpperCase());

  function normalize(raw: any) {
    const d = raw?.data ?? raw ?? {};
    const out: EField[] = [];
    const pgs: EPage[] = [];
    const push = (f: any, page?: string, pageTitle?: string) => {
      const key = f.key ?? f.id ?? f.path ?? f.name;
      if (!key) return;
      const parts = String(key).split('.');
      const pg = page ?? f.page ?? parts[0];
      out.push({ ...f, key, name: key, label: f.label ?? humanize(parts[parts.length - 1]), type: f.type ?? 'text', page: pg, group: f.group ?? f.section ?? (parts.length > 2 ? parts[1] : 'general') });
      if (!pgs.find((p) => p.id === pg)) pgs.push({ id: pg, title: pageTitle ?? humanize(pg), path: '' });
    };
    if (Array.isArray(d.pages)) {
      for (const p of d.pages) {
        const id = p.id ?? p.name ?? p.key;
        pgs.push({ id, title: p.title ?? p.label ?? humanize(id), path: p.path ?? p.route ?? '' });
        for (const f of fieldList(p.fields)) push(f, id, p.title);
      }
    } else if (d.pages && typeof d.pages === 'object') {
      for (const [id, p] of Object.entries<any>(d.pages)) {
        pgs.push({ id, title: p.title ?? humanize(id), path: p.path ?? '' });
        for (const f of fieldList(p.fields ?? p)) push(f, id);
      }
    }
    const flat = d.fields ?? (Array.isArray(d) ? d : []);
    if (Array.isArray(flat)) for (const f of flat) push(f);
    else if (flat && typeof flat === 'object') for (const [k, f] of Object.entries<any>(flat)) push({ key: k, ...f });
    return { fields: out, pages: pgs };
  }
  function unflatten(v: any) {
    const r = v?.data ?? v ?? {};
    return (r.values ?? r.draft ?? r) as Record<string, any>;
  }

  async function load() {
    loading = true; error = ''; missing = false;
    try {
      const [f, v] = await Promise.all([api.themeEditor.fields(), api.themeEditor.values().catch(() => ({}))]);
      const n = normalize(f);
      fields = n.fields; pages = n.pages;
      const vv = unflatten(v);
      const base: Record<string, any> = {};
      for (const fl of fields) base[fl.key] = vv[fl.key] ?? fl.default ?? (fl.type === 'boolean' ? false : fl.type === 'repeater' ? [] : fl.type === 'object' ? {} : '');
      values = base; dirty = false;
      if (!selPage || !pages.find((p) => p.id === selPage)) { selPage = pages[0]?.id ?? ''; selGroup = ''; }
    } catch (e) { error = errMsg(e); missing = (e as any)?.missing ?? false; } finally { loading = false; }
    loadRevs();
  }
  async function loadRevs() { try { revs = (await api.themeEditor.revisions()).items; } catch { revs = []; } }
  load();

  $effect(() => { JSON.stringify(values); if (!loading) dirty = true; });

  const pageFields = $derived(fields.filter((f) => f.page === selPage));
  const groups = $derived([...new Set(pageFields.map((f) => f.group))]);
  const shown = $derived(pageFields.filter((f) => !selGroup || f.group === selGroup));
  const curPage = $derived(pages.find((p) => p.id === selPage));
  const previewUrl = $derived.by(() => {
    let p = curPage?.path || (selPage === 'home' || selPage === 'index' ? '/' : '/' + selPage);
    if (!p.startsWith('/')) p = '/' + p;
    return p + (p.includes('?') ? '&' : '?') + 'fuse_preview=draft&_=' + nonce;
  });

  async function saveDraft() {
    busy = true;
    const r = await act(() => api.themeEditor.saveDraft(values), 'Draft saved');
    busy = false;
    if (r !== undefined) { dirty = false; nonce++; loadRevs(); }
    return r !== undefined;
  }
  async function publish() {
    if (dirty && !(await saveDraft())) return;
    busy = true;
    const r = await act(() => api.themeEditor.publish(), 'Published');
    busy = false;
    if (r !== undefined) { nonce++; loadRevs(); }
  }
  async function restore(r: any) {
    if (!confirm('Restore this revision into the draft?')) return;
    if ((await act(() => api.themeEditor.restore(r.id), 'Revision restored')) !== undefined) load();
  }
</script>

<PageHeader title="Theme editor" sub={dirty ? 'Unsaved changes' : ''}>
  <button class="btn" onclick={() => (showRevs = !showRevs)}>Revisions</button>
  <button class="btn" disabled={busy} onclick={saveDraft}>Save draft</button>
  <button class="btn btn-primary" disabled={busy} onclick={publish}>Publish</button>
</PageHeader>

<DataState {loading} {error} {missing} empty={!fields.length} emptyText="This theme declares no editable fields." onretry={load}>
  <div class="grid gap-4 lg:grid-cols-[14rem_22rem_1fr]" style="min-height: 70vh">
    <div class="card overflow-auto !p-2 text-sm">
      {#each pages as p (p.id)}
        <button class="w-full rounded px-2 py-1 text-left font-medium hover:bg-slate-100 {selPage === p.id && !selGroup ? 'bg-slate-100' : ''}" onclick={() => { selPage = p.id; selGroup = ''; }}>{p.title}</button>
        {#if selPage === p.id}
          {#each groups as g}
            <button class="ml-4 block w-[calc(100%-1rem)] rounded px-2 py-0.5 text-left text-slate-600 hover:bg-slate-100 {selGroup === g ? 'bg-indigo-50 text-indigo-700' : ''}" onclick={() => (selGroup = g)}>{humanize(g)}</button>
          {/each}
        {/if}
      {/each}
    </div>
    <div class="card space-y-4 overflow-auto">
      {#each shown as f (f.key)}
        <div>
          {#if f.type !== 'boolean'}<span class="label">{f.label}</span>{/if}
          <FieldInput def={f} bind:value={values[f.key]} />
          {#if f.help || f.description}<p class="mt-0.5 text-xs text-slate-400">{f.help ?? f.description}</p>{/if}
        </div>
      {/each}
    </div>
    <div class="flex min-w-0 flex-col">
      <div class="mb-2 flex items-center gap-1">
        {#each ['desktop', 'tablet', 'mobile'] as d}
          <button class="btn {device === d ? 'btn-primary' : ''}" onclick={() => (device = d as typeof device)}>{d}</button>
        {/each}
        <button class="btn ml-auto" onclick={() => nonce++}>Reload preview</button>
      </div>
      <div class="flex flex-1 justify-center overflow-auto rounded-lg border bg-slate-200 p-2">
        <iframe title="Preview" src={previewUrl} class="h-full min-h-[60vh] rounded bg-white shadow transition-all" style="width: {widths[device]}; max-width: 100%"></iframe>
      </div>
    </div>
  </div>
  {#if showRevs}
    <div class="card mt-4"><div class="label">Revision history</div>
      {#each revs as r (r.id)}<div class="flex items-center justify-between border-b py-1 text-sm last:border-0"><span>{r.created_at ? new Date(r.created_at).toLocaleString() : r.id} {#if r.status || r.kind}<span class="badge">{r.status ?? r.kind}</span>{/if}</span><button class="btn !px-2 !py-0.5" onclick={() => restore(r)}>Restore</button></div>{:else}<p class="text-sm text-slate-400">No revisions.</p>{/each}
    </div>
  {/if}
</DataState>
