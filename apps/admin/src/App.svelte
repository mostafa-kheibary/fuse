<script lang="ts">
  import { tick } from 'svelte';
  import { boot, session, route, can, logout, theme, setTheme, type ThemePref } from './lib/state.svelte';
  import Toasts from './components/Toasts.svelte';
  import ConfirmHost from './components/ConfirmHost.svelte';
  import Icon from './components/Icon.svelte';
  import StateView from './components/StateView.svelte';
  import PageHeader from './components/PageHeader.svelte';
  import ChangePassword from './components/ChangePassword.svelte';
  import Login from './pages/Login.svelte';
  import Dashboard from './pages/Dashboard.svelte';
  import Users from './pages/Users.svelte';
  import Roles from './pages/Roles.svelte';
  import ContentTypes from './pages/ContentTypes.svelte';
  import ContentIndex from './pages/ContentIndex.svelte';
  import ContentList from './pages/ContentList.svelte';
  import ContentEditor from './pages/ContentEditor.svelte';
  import Blog from './pages/Blog.svelte';
  import Media from './pages/Media.svelte';
  import Themes from './pages/Themes.svelte';
  import ThemeEditor from './pages/ThemeEditor.svelte';
  import Plugins from './pages/Plugins.svelte';
  import Settings from './pages/Settings.svelte';
  import AuditLogs from './pages/AuditLogs.svelte';
  import Jobs from './pages/Jobs.svelte';
  import PluginPage from './pages/PluginPage.svelte';
  import CommandPalette from './components/CommandPalette.svelte';

  boot();

  type Item = { href: string; title: string; perm?: string; icon?: string };
  const groups: { label: string; items: Item[] }[] = [
    { label: 'Overview', items: [
      { href: '/', title: 'Dashboard', icon: 'dashboard' }
    ] },
    { label: 'Content', items: [
      { href: '/content', title: 'Content', perm: 'content.read', icon: 'files' },
      { href: '/blog', title: 'Blog', perm: 'content.read', icon: 'newspaper' },
      { href: '/media', title: 'Media', perm: 'media.read', icon: 'image' },
      { href: '/content-types', title: 'Content types', perm: 'content_types.manage', icon: 'shapes' }
    ] },
    { label: 'Site', items: [
      { href: '/themes', title: 'Themes', perm: 'themes.manage', icon: 'palette' },
      { href: '/theme-editor', title: 'Theme editor', perm: 'themes.manage', icon: 'brush' },
      { href: '/settings', title: 'Settings', perm: 'settings.read', icon: 'settings' }
    ] },
    { label: 'Extensions', items: [{ href: '/plugins', title: 'Plugins', perm: 'plugins.manage', icon: 'puzzle' }] },
    { label: 'People', items: [
      { href: '/users', title: 'Users', perm: 'users.read', icon: 'users' },
      { href: '/roles', title: 'Roles and permissions', perm: 'roles.manage', icon: 'shield' }
    ] },
    { label: 'System', items: [
      { href: '/audit', title: 'Audit log', perm: 'audit.read', icon: 'scroll' },
      { href: '/jobs', title: 'Background jobs', perm: 'jobs.manage', icon: 'activity' }
    ] }
  ];
  // Plugin pages registered through cms.admin.register_navigation, already filtered by the server.
  const pluginItems = $derived<Item[]>(
    [...session.registry.nav]
      .filter((n) => can(n.permission))
      .sort((a, b) => (a.order ?? 100) - (b.order ?? 100))
      .map((n) => {
        const pid = n.plugin || session.registry.pages.find((p) => p.path === n.path)?.plugin || '';
        return { title: n.title, icon: 'layers', href: pid ? `/plugin/${pid}${n.path.startsWith('/') ? '' : '/'}${n.path}` : n.path };
      })
  );
  const visible = $derived(
    groups
      .map((g) => ({ ...g, items: [...g.items.filter((i) => can(i.perm)), ...(g.label === 'Extensions' ? pluginItems : [])] }))
      .filter((g) => g.items.length)
  );
  const seg = $derived(route.path.split('/').filter(Boolean));
  function isCurrent(href: string) {
    if (href === '/') return route.path === '/';
    if (href === '/content') return seg[0] === 'content';
    return route.path === href || route.path.startsWith(href + '/');
  }
  const crumbs = $derived.by(() => {
    for (const g of visible) {
      const it = g.items.find((i) => isCurrent(i.href));
      if (it) return it.href === '/' ? [{ label: it.title }] : [{ label: g.label }, { label: it.title, href: route.path === it.href ? undefined : it.href }];
    }
    return [{ label: 'Page not found' }];
  });

  // ---- desktop sidebar can be hidden; the choice is remembered
  const SIDE_KEY = 'fuse-admin-sidebar';
  let sideOpen = $state(true);
  try { sideOpen = localStorage.getItem(SIDE_KEY) !== 'closed'; } catch { /* private mode */ }
  const isDesktop = () => window.matchMedia('(min-width: 1024px)').matches;
  function toggleNav() {
    if (!isDesktop()) { openSheet(); return; }
    sideOpen = !sideOpen;
    try { localStorage.setItem(SIDE_KEY, sideOpen ? 'open' : 'closed'); } catch { /* private mode */ }
  }

  // ---- mobile navigation sheet: native modal dialog (focus trap, Escape), focus returns to the trigger
  let sheet = $state<HTMLDialogElement>();
  let trigger = $state<HTMLButtonElement>();
  function openSheet() { sheet?.showModal(); }
  function closeSheet() { if (sheet?.open) sheet.close(); }
  $effect(() => { void route.path; closeSheet(); });

  // ---- move focus to the page on navigation so screen readers announce the new page
  let mainEl = $state<HTMLElement>();
  let lastPath = '';
  $effect(() => {
    const p = route.path;
    if (lastPath && p !== lastPath) tick().then(() => { mainEl?.focus({ preventScroll: true }); window.scrollTo(0, 0); });
    lastPath = p;
  });

  // ---- command palette (Ctrl/Cmd+K): jump to any page in the navigation
  let paletteOpen = $state(false);
  const isMac = typeof navigator !== 'undefined' && /Mac|iPhone|iPad/.test(navigator.platform);
  function onKey(e: KeyboardEvent) {
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k' && session.user) { e.preventDefault(); paletteOpen = !paletteOpen; }
  }

  let pwOpen = $state(false);
  const prefs: { v: ThemePref; label: string; icon: string }[] = [
    { v: 'light', label: 'Light', icon: 'sun' }, { v: 'dark', label: 'Dark', icon: 'moon' }, { v: 'system', label: 'System', icon: 'monitor' }
  ];
  const isDark = $derived(theme.pref === 'dark' || (theme.pref === 'system' && typeof window !== 'undefined' && window.matchMedia('(prefers-color-scheme: dark)').matches));
  const name = $derived(session.user?.display_name || session.user?.email || '');
  const initials = $derived(
    (session.user?.display_name || session.user?.email || '?')
      .split(/[\s@._-]+/).filter(Boolean).slice(0, 2).map((w) => w[0]).join('').toUpperCase()
  );
  const host = typeof location !== 'undefined' ? location.host : '';
</script>

{#snippet navigation(where: string)}
  <div class="flex min-h-full flex-col">
    <a href="#/" class="mx-3 mt-3 mb-2 flex items-center gap-3 rounded-lg p-2 text-ink no-underline hover:bg-hover">
      <span class="avatar bg-accent text-on-accent">F</span>
      <span class="min-w-0 leading-tight">
        <span class="block truncate text-[15px] font-semibold">Fuse</span>
        <span class="block truncate text-dense text-muted">{host || 'Admin'}</span>
      </span>
    </a>
    <nav aria-label="Main" class="flex-1 px-3 pb-4">
      {#each visible as g (g.label)}
        <p id={'grp-' + where + '-' + g.label} class="mt-5 mb-1 px-3 text-dense font-medium text-muted">{g.label}</p>
        <ul aria-labelledby={'grp-' + where + '-' + g.label} class="space-y-0.5">
          {#each g.items as it (it.href)}
            {@const on = isCurrent(it.href)}
            <li>
              <a href={'#' + it.href} aria-current={on ? 'page' : undefined}
                class="flex min-h-9 items-center gap-3 rounded-lg px-3 text-[14px] no-underline transition-colors max-lg:min-h-[44px] {on ? 'bg-hover font-medium text-ink' : 'text-ink/80 hover:bg-hover hover:text-ink'}">
                <Icon name={it.icon ?? 'dot'} size={17} class={on ? 'text-ink' : 'text-muted'} /><span class="truncate">{it.title}</span>
              </a>
            </li>
          {/each}
        </ul>
      {/each}
    </nav>
    <div class="sticky bottom-0 border-t border-rule bg-side p-3">
      <button type="button" popovertarget={'user-menu-' + where} class="flex w-full min-w-0 items-center gap-3 rounded-lg p-2 text-left hover:bg-hover max-lg:min-h-[44px]" aria-label="Account menu for {name}">
        <span class="avatar border border-rule bg-sheet text-muted">{initials}</span>
        <span class="min-w-0 flex-1 leading-tight">
          <span class="block truncate font-medium">{session.user?.display_name || 'Signed in'}</span>
          <span class="block truncate text-dense text-muted">{session.user?.email}</span>
        </span>
        <Icon name="chevrons-ud" size={15} class="text-muted" />
      </button>
      <div id={'user-menu-' + where} popover class="user-menu m-0 w-[240px] rounded-xl border border-rule bg-sheet p-1.5 text-ink shadow-float">
        <div class="flex items-center gap-3 px-2 pt-1.5 pb-2.5">
          <span class="avatar border border-rule bg-hover text-muted">{initials}</span>
          <span class="min-w-0 leading-tight"><span class="block truncate font-medium">{session.user?.display_name || 'Signed in'}</span><span class="block truncate text-dense text-muted">{session.user?.email}</span></span>
        </div>
        <fieldset class="border-t border-rule px-2 pt-2.5 pb-2">
          <legend class="sr-only">Colour theme</legend>
          <div class="grid grid-cols-3 gap-1 rounded-lg bg-hover p-1">
            {#each prefs as p (p.v)}
              <label class="theme-opt flex min-h-7 items-center justify-center gap-1.5 rounded-md text-dense max-lg:min-h-[40px] {theme.pref === p.v ? 'bg-sheet font-medium text-ink shadow-card' : 'text-muted hover:text-ink'}">
                <input type="radio" name={'theme-' + where} class="sr-only" value={p.v} checked={theme.pref === p.v} onchange={() => setTheme(p.v)} /><Icon name={p.icon} size={13} />{p.label}
              </label>
            {/each}
          </div>
        </fieldset>
        <div class="border-t border-rule pt-1">
          <button type="button" class="btn btn-quiet w-full justify-start gap-2.5 font-normal" onclick={(e) => { (e.currentTarget.closest('[popover]') as HTMLElement)?.hidePopover(); closeSheet(); pwOpen = true; }}><Icon name="key" size={15} class="text-muted" />Change password</button>
          <button type="button" class="btn btn-quiet w-full justify-start gap-2.5 font-normal" onclick={logout}><Icon name="logout" size={15} class="text-muted" />Sign out</button>
        </div>
      </div>
    </div>
  </div>
{/snippet}

<svelte:window onkeydown={onKey} />
<a href="#main" class="skip-link" onclick={(e) => { e.preventDefault(); document.getElementById('main')?.focus(); }}>Skip to main content</a>
<Toasts />
<ConfirmHost />

{#if !session.ready}
  <p class="p-8 text-muted" role="status">Loading the admin</p>
{:else if !session.user}
  <Login />
{:else}
  <div class="lg:grid lg:min-h-dvh {sideOpen ? 'lg:grid-cols-[264px_minmax(0,1fr)]' : 'lg:grid-cols-[minmax(0,1fr)]'}">
    {#if sideOpen}
      <div class="hidden border-r border-rule bg-side lg:block">
        <aside class="sticky top-0 h-dvh overflow-y-auto" aria-label="Sidebar">
          {@render navigation('side')}
        </aside>
      </div>
    {/if}

    <div class="min-w-0">
      <header class="sticky top-0 z-30 flex h-14 items-center gap-2 border-b border-rule bg-paper/85 px-3 backdrop-blur-md sm:px-4">
        <button bind:this={trigger} type="button" class="btn btn-quiet btn-icon" aria-label={sideOpen ? 'Toggle navigation' : 'Show navigation'} aria-haspopup="dialog" onclick={toggleNav}><Icon name="panel" size={18} /></button>
        <span class="mx-1 h-5 w-px bg-rule" aria-hidden="true"></span>
        <nav aria-label="Breadcrumb" class="min-w-0 flex-1">
          <ol class="flex min-w-0 items-center gap-1.5 text-[14px]">
            {#each crumbs as c, i (i)}
              {#if i}<li aria-hidden="true"><Icon name="chevron" size={14} class="text-muted" /></li>{/if}
              <li class="min-w-0 truncate {i === crumbs.length - 1 ? 'font-medium text-ink' : 'text-muted max-sm:hidden'}" aria-current={i === crumbs.length - 1 ? 'page' : undefined}>
                {#if c.href}<a href={'#' + c.href} class="text-muted no-underline hover:text-ink">{c.label}</a>{:else}{c.label}{/if}
              </li>
            {/each}
          </ol>
        </nav>
        <button type="button" class="btn btn-sm h-9 justify-start gap-2 pr-1.5 pl-3 font-normal text-muted sm:w-[220px]" onclick={() => (paletteOpen = true)} aria-label="Search pages" aria-keyshortcuts={isMac ? 'Meta+K' : 'Control+K'}>
          <Icon name="search" size={15} /><span class="flex-1 text-left max-sm:sr-only">Search</span><kbd class="kbd max-sm:hidden">{isMac ? '⌘' : 'Ctrl'} K</kbd>
        </button>
        <button type="button" class="btn btn-quiet btn-icon" aria-label={isDark ? 'Switch to light theme' : 'Switch to dark theme'} onclick={() => setTheme(isDark ? 'light' : 'dark')}>
          <Icon name={isDark ? 'moon' : 'sun'} size={18} />
        </button>
      </header>

      <dialog bind:this={sheet} aria-label="Navigation" class="sheet m-0 h-dvh max-h-dvh w-[min(300px,88vw)] max-w-none overflow-y-auto border-r border-rule bg-side p-0 text-ink backdrop:bg-black/40 lg:hidden"
        onclose={() => trigger?.focus()} onclick={(e) => { if (e.target === sheet) closeSheet(); }}>
        <button type="button" class="btn btn-quiet btn-icon absolute top-4 right-3 z-10" aria-label="Close navigation" onclick={closeSheet}><Icon name="close" size={18} /></button>
        {@render navigation('sheet')}
      </dialog>

      <main id="main" bind:this={mainEl} tabindex="-1" class="min-w-0 px-4 pt-7 pb-16 sm:px-6 lg:px-9 lg:pt-9">
        <div class="mx-auto max-w-[1400px]">
          {#if route.path === '/'}<Dashboard />
          {:else if seg[0] === 'content-types'}{#if can('content_types.manage')}<ContentTypes />{:else}{@render denied('Content types')}{/if}
          {:else if seg[0] === 'content' && seg[1] && seg[2]}{#key seg[1] + '/' + seg[2]}<ContentEditor type={seg[1]} id={seg[2]} />{/key}
          {:else if seg[0] === 'content' && seg[1]}{#key seg[1]}<ContentList type={seg[1]} />{/key}
          {:else if seg[0] === 'content'}<ContentIndex />
          {:else if seg[0] === 'blog'}{#key seg[1] ?? ''}<Blog view={seg[1] ?? ''} />{/key}
          {:else if seg[0] === 'media'}<Media />
          {:else if seg[0] === 'themes'}<Themes />
          {:else if seg[0] === 'theme-editor'}<ThemeEditor />
          {:else if seg[0] === 'plugins'}<Plugins />
          {:else if seg[0] === 'plugin'}{#key route.path}<PluginPage />{/key}
          {:else if seg[0] === 'users'}<Users />
          {:else if seg[0] === 'roles'}<Roles />
          {:else if seg[0] === 'settings'}<Settings />
          {:else if seg[0] === 'audit'}<AuditLogs />
          {:else if seg[0] === 'jobs'}<Jobs />
          {:else}
            <PageHeader title="Page not found" />
            <StateView kind="empty" title="There is no admin page at {route.path}." body="The link may be old, or the plugin that added this page may have been deactivated.">
              {#snippet action()}<a class="btn btn-primary" href="#/">Go to the dashboard</a>{/snippet}
            </StateView>
          {/if}
        </div>
      </main>
    </div>
  </div>
  {#if pwOpen}<ChangePassword onclose={() => (pwOpen = false)} />{/if}
  {#if paletteOpen}<CommandPalette groups={visible} onclose={() => (paletteOpen = false)} />{/if}
{/if}

{#snippet denied(what: string)}
  <PageHeader title={what} />
  <StateView kind="forbidden" title="You do not have permission to open this page." body="Ask an administrator to add the permission to one of your roles." />
{/snippet}

<style>
  .skip-link {
    position: fixed; top: 8px; left: 8px; z-index: 100; padding: 8px 12px;
    background: var(--sheet); color: var(--ink); border: 1px solid var(--edge); border-radius: 8px;
    transform: translateY(-200%);
  }
  .skip-link:focus { transform: none; }
  .theme-opt:has(input:focus-visible) { outline: 2px solid var(--ink); outline-offset: 2px; position: relative; z-index: 1; }
  /* Anchor the account popover just above its button (fallback: centred by the UA). */
  .user-menu:popover-open { position: fixed; inset: auto auto 72px 12px; }
  .sheet[open] { animation: slide-in 120ms ease-out; }
  @keyframes slide-in { from { transform: translateX(-12px); opacity: 0; } to { transform: none; opacity: 1; } }
</style>
