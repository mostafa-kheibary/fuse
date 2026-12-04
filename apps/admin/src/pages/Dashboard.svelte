<script lang="ts">
  import { api, type ContentItem, type ContentType, type PluginInfo, type ThemeInfo, type AuditEntry } from '../lib/api';
  import { session, loader, can, fmtDate, plural } from '../lib/state.svelte';
  import { describeAction } from '../lib/format';
  import PageHeader from '../components/PageHeader.svelte';
  import Loadable from '../components/Loadable.svelte';
  import Status from '../components/Status.svelte';
  import PluginMount from '../components/PluginMount.svelte';
  import Icon from '../components/Icon.svelte';
  import AreaChart from '../components/charts/AreaChart.svelte';
  import Donut from '../components/charts/Donut.svelte';

  // The dashboard answers one question: what needs my attention now? Every figure here comes from the API.
  const canContent = can('content.read');
  const types = loader(() => api.contentTypes.list(), [] as ContentType[]);
  const typeLabel = (n: string) => types.s.data.find((t) => t.name === n)?.label || n;

  async function byStatus(status: string, order: string) {
    const ts = await api.contentTypes.list();
    const lists = await Promise.all(ts.map((t) => api.content.list({ type: t.name, status, order, limit: 6 })));
    return { items: lists.flatMap((l) => l.items), total: lists.reduce((n, l) => n + l.total, 0) };
  }
  const drafts = loader(async () => {
    const r = await byStatus('draft', 'updated');
    r.items.sort((a, b) => b.updated_at.localeCompare(a.updated_at));
    return { items: r.items.slice(0, 6), total: r.total };
  }, { items: [] as ContentItem[], total: 0 }, { lazy: !canContent });
  const scheduled = loader(async () => {
    const r = await byStatus('scheduled', 'oldest');
    r.items.sort((a, b) => (a.publish_at ?? '').localeCompare(b.publish_at ?? ''));
    return { items: r.items.slice(0, 6), total: r.total };
  }, { items: [] as ContentItem[], total: 0 }, { lazy: !canContent });

  const plugins = loader(() => api.plugins.list(), [] as PluginInfo[], { lazy: !can('plugins.manage') });
  const problems = $derived(plugins.s.data.filter((p) => p.active && (['degraded', 'failing', 'failed'].includes(p.health?.status) || p.health?.consecutive_errors > 0)));
  const site = loader(async () => {
    const t = await api.themes.list();
    const active = t.items.find((x) => x.active) ?? null;
    let hasDraft = false;
    if (active) { try { hasDraft = (await api.themeEditor.values()).has_draft; } catch { /* the theme may declare no fields */ } }
    return { active, hasDraft, count: t.items.length };
  }, { active: null as ThemeInfo | null, hasDraft: false, count: 0 }, { lazy: !can('themes.manage') });

  let wdata = $state<Record<string, any>>({});
  $effect(() => {
    for (const w of session.registry.widgets) {
      const src = w.source ?? w.endpoint;
      if (!w.component && src && wdata[w.id] === undefined) {
        wdata[w.id] = { loading: true };
        api.get(src).then((d) => (wdata[w.id] = { data: d })).catch((e) => (wdata[w.id] = { error: e.message }));
      }
    }
  });
  // Totals per content type and status, for the stat cards and the "content by type" chart.
  const counts = loader(async () => {
    const ts = await api.contentTypes.list();
    const rows = await Promise.all(ts.map(async (t) => {
      const [all, pub, draft, sched] = await Promise.all(
        [undefined, 'published', 'draft', 'scheduled'].map((status) => api.content.list({ type: t.name, status, limit: 1 }).then((l) => l.total))
      );
      return { type: t.name, label: t.label || t.name, all, pub, draft, sched };
    }));
    const sum = (k: 'all' | 'pub' | 'draft' | 'sched') => rows.reduce((n, r) => n + r[k], 0);
    return { rows, all: sum('all'), pub: sum('pub'), draft: sum('draft'), sched: sum('sched') };
  }, { rows: [] as { type: string; label: string; all: number; pub: number; draft: number; sched: number }[], all: 0, pub: 0, draft: 0, sched: 0 }, { lazy: !canContent });

  // Audit events per day over the last 30 days.
  const DAYS = 30;
  const activity = loader(() => api.audit.list({ limit: 500 }), [] as AuditEntry[], { lazy: !can('audit.read') });
  const dayFmt = new Intl.DateTimeFormat(undefined, { month: 'short', day: 'numeric' });
  const series = $derived.by(() => {
    const start = new Date(); start.setHours(0, 0, 0, 0); start.setDate(start.getDate() - (DAYS - 1));
    const buckets = Array.from({ length: DAYS }, (_, i) => { const d = new Date(start); d.setDate(d.getDate() + i); return { label: dayFmt.format(d), value: 0 }; });
    for (const a of activity.s.data) {
      const d = new Date(a.created_at); d.setHours(0, 0, 0, 0);
      const i = Math.round((+d - +start) / 86400000);
      if (i >= 0 && i < DAYS) buckets[i].value++;
    }
    return buckets;
  });
  const activeUsers = $derived(new Set(activity.s.data.map((a) => a.user_email).filter(Boolean)).size);
  const today = new Intl.DateTimeFormat(undefined, { weekday: 'long', year: 'numeric', month: 'long', day: 'numeric' }).format(new Date());
  const initials = (s?: string | null) => (s || 'System').split(/[\s@._-]+/).filter(Boolean).slice(0, 2).map((w) => w[0]).join('').toUpperCase();

  const scalar = (v: any) => v === null || ['string', 'number', 'boolean'].includes(typeof v);
  const humanKey = (k: string) => { const s = k.replace(/[_-]+/g, ' '); return s.charAt(0).toUpperCase() + s.slice(1); };
  const editHref = (c: ContentItem) => `#/content/${c.content_type}/${c.id}`;
  const greetingName = session.user?.display_name || '';
</script>

<PageHeader title="Dashboard" description={greetingName ? `Welcome back, ${greetingName}. Here is what needs your attention.` : 'Here is what needs your attention.'}>
  <span class="hidden text-[14px] text-muted md:inline">{today}</span>
  {#if can('content.create')}<a class="btn btn-primary" href="#/content/article/new"><Icon name="pen" size={15} />Write an article</a>{/if}
</PageHeader>

{#snippet stat(title: string, icon: string, value: string | number, note: string, href: string)}
  <div class="card card-pad relative flex min-h-[140px] flex-col">
    <div class="flex items-start justify-between gap-3">
      <p class="text-[14px] font-medium">{#if href}<a href={href} class="text-ink no-underline after:absolute after:inset-0 after:rounded-xl hover:underline">{title}</a>{:else}{title}{/if}</p>
      <Icon name={icon} size={17} class="text-muted" />
    </div>
    <p class="mt-auto pt-4 text-[30px] leading-none font-bold tracking-[-0.02em] tnum">{value}</p>
    <p class="mt-2 text-dense text-muted">{note}</p>
  </div>
{/snippet}

<div class="space-y-6">
  {#if canContent || can('plugins.manage')}
    <section aria-label="Totals" class="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
      {#if canContent}
        {@const c = counts.s.data}
        {@const ready = counts.s.loaded}
        {@render stat('Published', 'files', ready ? c.pub : '–', ready ? `of ${plural(c.all, 'item')} across ${plural(c.rows.length, 'type')}` : 'Counting', '#/content')}
        {@render stat('Drafts', 'pen', ready ? c.draft : '–', 'waiting to be published', '')}
        {@render stat('Scheduled', 'clock', ready ? c.sched : '–', 'set to publish later', '')}
      {/if}
      {#if can('plugins.manage')}
        {@const act = plugins.s.data.filter((p) => p.active).length}
        {@render stat('Active plugins', 'puzzle', plugins.s.loaded ? act : '–', problems.length ? `${problems.length} reporting errors` : 'none reporting errors', '#/plugins')}
      {:else if can('audit.read')}
        {@render stat('Active people', 'users', activity.s.loaded ? activeUsers : '–', 'in the recent audit log', '')}
      {/if}
    </section>
  {/if}

  {#if can('audit.read') || canContent}
    <div class="grid gap-6 xl:grid-cols-[minmax(0,1.6fr)_minmax(0,1fr)]">
      {#if can('audit.read')}
        <section class="card card-pad min-w-0" aria-labelledby="d-chart">
          <h2 id="d-chart" class="card-title">Activity</h2>
          <p class="card-desc">Recorded actions per day, last {DAYS} days</p>
          <div class="mt-6">
            <Loadable s={activity.s} what="activity" onretry={activity.reload} compact>
              <AreaChart points={series} label="Actions" />
            </Loadable>
          </div>
        </section>
      {/if}
      {#if canContent}
        <section class="card card-pad min-w-0" aria-labelledby="d-types">
          <h2 id="d-types" class="card-title">Content by type</h2>
          <p class="card-desc">Every item, whatever its status</p>
          <div class="mt-6">
            <Loadable s={counts.s} what="content totals" onretry={counts.reload} compact empty={!counts.s.data.rows.length}
              emptyTitle="No content types yet." emptyBody="Create a content type to start writing.">
              <Donut label="Content by type" centerLabel="Items" slices={counts.s.data.rows.map((r) => ({ label: r.label, value: r.all, href: '#/content/' + r.type }))} />
            </Loadable>
          </div>
        </section>
      {/if}
    </div>
  {/if}

  <div class="grid gap-6 xl:grid-cols-3">
    {#if canContent}
      <section class="card min-w-0" aria-labelledby="d-drafts">
        <div class="flex items-baseline justify-between gap-3 px-6 pt-5">
          <div><h2 id="d-drafts" class="card-title">Drafts</h2><p class="card-desc">Most recently edited</p></div>
          {#if drafts.s.data.total}<span class="text-dense text-muted">{plural(drafts.s.data.total, 'draft')}</span>{/if}
        </div>
        <div class="px-3 pt-3 pb-3">
          <Loadable s={drafts.s} what="drafts" onretry={drafts.reload} compact empty={!drafts.s.data.items.length}
            emptyTitle="No drafts waiting." emptyBody="Everything written has been published or scheduled.">
            <ul>
              {#each drafts.s.data.items as c (c.id)}
                <li><a href={editHref(c)} class="block rounded-lg px-3 py-2.5 text-ink no-underline hover:bg-hover">
                  <span class="block truncate font-medium">{c.title || 'Untitled'}</span>
                  <span class="meta block truncate">{typeLabel(c.content_type)} · {fmtDate(c.updated_at)}{c.author_name ? ' · ' + c.author_name : ''}</span>
                </a></li>
              {/each}
            </ul>
            {#if drafts.s.data.total > drafts.s.data.items.length}<p class="px-3 pt-1 text-dense"><a href="#/content">See all drafts</a></p>{/if}
          </Loadable>
        </div>
      </section>

      <section class="card min-w-0" aria-labelledby="d-sched">
        <div class="flex items-baseline justify-between gap-3 px-6 pt-5">
          <div><h2 id="d-sched" class="card-title">Scheduled</h2><p class="card-desc">Next to go live</p></div>
          {#if scheduled.s.data.total}<span class="text-dense text-muted">{plural(scheduled.s.data.total, 'item')}</span>{/if}
        </div>
        <div class="px-3 pt-3 pb-3">
          <Loadable s={scheduled.s} what="scheduled items" onretry={scheduled.reload} compact empty={!scheduled.s.data.items.length}
            emptyTitle="Nothing is scheduled." emptyBody="To publish later, open a draft and set a publish date under Publishing.">
            <ul>
              {#each scheduled.s.data.items as c (c.id)}
                <li><a href={editHref(c)} class="block rounded-lg px-3 py-2.5 text-ink no-underline hover:bg-hover">
                  <span class="block truncate font-medium">{c.title || 'Untitled'}</span>
                  <span class="meta block truncate">{typeLabel(c.content_type)} · publishes {fmtDate(c.publish_at)}</span>
                </a></li>
              {/each}
            </ul>
          </Loadable>
        </div>
      </section>
    {/if}

    <div class="min-w-0 space-y-6">
      {#if can('themes.manage') || can('plugins.manage')}
        <section class="card card-pad" aria-labelledby="d-site">
          <h2 id="d-site" class="card-title">Site</h2>
          <p class="card-desc">Theme and plugin health</p>
          <div class="mt-4 divide-y divide-rule">
            {#if can('themes.manage')}
              <Loadable s={site.s} what="the theme" onretry={site.reload} compact>
                <div class="flex items-start gap-3 py-3">
                  <span class="avatar bg-brand-soft text-brand"><Icon name="palette" size={16} /></span>
                  <div class="min-w-0">
                    {#if site.s.data.active}
                      <p class="font-medium">{site.s.data.active.name} <span class="text-dense font-normal text-muted">{site.s.data.active.version}</span></p>
                      <p class="meta">Active theme</p>
                      {#if !site.s.data.active.built}<p class="mt-1.5"><Status value="unbuilt" label="Build failed or missing" /></p>{/if}
                      {#if site.s.data.hasDraft}<p class="mt-1 text-dense">Unpublished theme changes. <a href="#/theme-editor">Review</a></p>{/if}
                    {:else}
                      <p class="font-medium">No active theme</p>
                      <p class="meta">The public site has nothing to show. <a href="#/themes">Activate a theme</a></p>
                    {/if}
                  </div>
                </div>
              </Loadable>
            {/if}
            {#if can('plugins.manage')}
              <Loadable s={plugins.s} what="plugins" onretry={plugins.reload} compact>
                <div class="flex items-start gap-3 py-3">
                  <span class="avatar {problems.length ? 'bg-danger/10 text-danger' : 'bg-success/10 text-success'}"><Icon name={problems.length ? 'alert' : 'check'} size={16} /></span>
                  <div class="min-w-0 flex-1">
                    {#if problems.length}
                      <p class="font-medium">{plural(problems.length, 'plugin')} need attention</p>
                      <ul class="mt-1.5 space-y-2">
                        {#each problems as p (p.id)}
                          <li>
                            <Status value={p.health.status === 'ok' ? 'degraded' : p.health.status} label="{p.name}: {p.health.status === 'ok' ? 'recent errors' : p.health.status}" />
                            {#if p.health.last_error}<p class="mt-0.5 break-words text-dense text-muted">{p.health.last_error}</p>{/if}
                          </li>
                        {/each}
                      </ul>
                      <p class="mt-2 text-dense"><a href="#/plugins">Open plugins</a></p>
                    {:else}
                      <p class="font-medium">All plugins healthy</p>
                      <p class="meta">{plural(plugins.s.data.filter((p) => p.active).length, 'active plugin')}, none reporting errors</p>
                    {/if}
                  </div>
                </div>
              </Loadable>
            {/if}
          </div>
        </section>
      {/if}

      {#if can('audit.read')}
        <section class="card card-pad" aria-labelledby="d-audit">
          <div class="flex items-baseline justify-between gap-3">
            <div><h2 id="d-audit" class="card-title">Recent activity</h2><p class="card-desc">Latest actions on this site</p></div>
            <a href="#/audit" class="text-dense">View all</a>
          </div>
          <div class="mt-4">
            <Loadable s={activity.s} what="recent activity" onretry={activity.reload} compact empty={!activity.s.data.length}
              emptyTitle="No activity recorded yet." emptyBody="Sign-ins, edits and installs appear here as they happen.">
              <ol class="space-y-4">
                {#each activity.s.data.slice(0, 7) as a (a.id)}
                  <li class="flex items-start gap-3">
                    <span class="avatar h-8 w-8 rounded-full border border-rule bg-hover text-[11px] text-muted">{initials(a.user_email)}</span>
                    <div class="min-w-0">
                      <p class="leading-snug"><span class="font-medium">{a.user_email ?? 'System'}</span> <span class="text-muted">{describeAction(a.action).toLowerCase()}</span></p>
                      <p class="meta">{fmtDate(a.created_at)}</p>
                    </div>
                  </li>
                {/each}
              </ol>
            </Loadable>
          </div>
        </section>
      {/if}
    </div>
  </div>

  {#if session.registry.widgets.length}
    <section aria-labelledby="d-widgets">
      <h2 id="d-widgets" class="mb-3 text-[16px] font-semibold">From plugins</h2>
      <div class="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
        {#each session.registry.widgets as w (w.plugin + ':' + w.id)}
          <div class="card card-pad min-w-0">
            <div class="flex items-start justify-between gap-3">
              <h3 class="text-[14px] font-medium">{w.title || w.id}</h3>
              <span class="mono text-muted">{w.plugin}</span>
            </div>
            <div class="mt-3">
              {#if w.component}
                <PluginMount component={w.component.includes(':') ? w.component : (w.plugin ?? '') + ':' + w.component} pluginId={w.plugin} />
              {:else if wdata[w.id]?.error}<p class="text-danger" role="alert">Could not load this widget: {wdata[w.id].error}</p>
              {:else if wdata[w.id]?.data !== undefined}
                {@const d = wdata[w.id].data}
                {#if d && typeof d === 'object' && !Array.isArray(d) && Object.values(d).every(scalar)}
                  <dl class="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1">
                    {#each Object.entries(d) as [k, v]}<dt class="text-muted">{humanKey(k)}</dt><dd class="text-right font-medium">{String(v)}</dd>{/each}
                  </dl>
                {:else}<pre class="overflow-auto mono text-muted">{JSON.stringify(d, null, 2)}</pre>{/if}
              {:else if w.value !== undefined}<p class="text-[28px] leading-none font-bold tracking-[-0.02em]">{w.value}</p>
              {:else}<p class="text-muted">Loading</p>{/if}
            </div>
          </div>
        {/each}
      </div>
    </section>
  {/if}
</div>

{#if !canContent && !can('themes.manage') && !can('plugins.manage') && !can('audit.read') && !session.registry.widgets.length}
  <p class="text-muted">Your roles do not include any dashboard sections. Use the navigation to open the pages you can work on.</p>
{/if}
