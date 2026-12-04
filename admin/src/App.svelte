<script lang="ts">
  import { boot, session, route, can, logout, go } from './lib/state.svelte';
  import Toasts from './components/Toasts.svelte';
  import Login from './pages/Login.svelte';
  import Dashboard from './pages/Dashboard.svelte';
  import Users from './pages/Users.svelte';
  import Roles from './pages/Roles.svelte';
  import ContentTypes from './pages/ContentTypes.svelte';
  import ContentList from './pages/ContentList.svelte';
  import ContentEditor from './pages/ContentEditor.svelte';
  import Blog from './pages/Blog.svelte';
  import Media from './pages/Media.svelte';
  import Themes from './pages/Themes.svelte';
  import ThemeEditor from './pages/ThemeEditor.svelte';
  import Plugins from './pages/Plugins.svelte';
  import Settings from './pages/Settings.svelte';
  import AuditLogs from './pages/AuditLogs.svelte';
  import PluginPage from './pages/PluginPage.svelte';

  boot();

  const core = [
    { path: '/', title: 'Dashboard', perm: '' },
    { path: '/content', title: 'Content', perm: '' },
    { path: '/content-types', title: 'Content types', perm: '' },
    { path: '/blog', title: 'Blog', perm: '' },
    { path: '/media', title: 'Media', perm: '' },
    { path: '/themes', title: 'Themes', perm: '' },
    { path: '/theme-editor', title: 'Theme editor', perm: '' },
    { path: '/plugins', title: 'Plugins', perm: '' },
    { path: '/users', title: 'Users', perm: '' },
    { path: '/roles', title: 'Roles & permissions', perm: '' },
    { path: '/settings', title: 'Settings', perm: '' },
    { path: '/audit', title: 'Audit logs', perm: '' }
  ];
  const pluginNav = $derived(
    [...session.registry.nav]
      .filter((n) => can(n.permission))
      .sort((a, b) => (a.order ?? 100) - (b.order ?? 100))
      .map((n) => {
        const pid = n.plugin_id || session.registry.pages.find((p) => p.path === n.path)?.plugin_id || session.registry.pages.find((p) => p.path === n.path)?.component?.split(':')[0] || '';
        return { title: n.title, href: pid ? `/plugin/${pid}${n.path.startsWith('/') ? '' : '/'}${n.path}` : n.path };
      })
  );
  const active = (p: string) => (p === '/' ? route.path === '/' : route.path === p || route.path.startsWith(p + '/'));
  const seg = $derived(route.path.split('/').filter(Boolean));
</script>

<Toasts />
{#if !session.ready}
  <div class="p-8 text-sm text-slate-500">Loading…</div>
{:else if !session.user}
  <Login />
{:else}
  <div class="flex min-h-screen">
    <aside class="w-56 shrink-0 border-r border-slate-200 bg-slate-900 text-slate-200">
      <div class="px-4 py-4 text-lg font-bold text-white">Fuse</div>
      <nav class="flex flex-col px-2 pb-4 text-sm">
        {#each core as n}
          <a href={'#' + n.path} class="rounded px-3 py-1.5 hover:bg-slate-800 {active(n.path) ? 'bg-slate-800 text-white' : ''}">{n.title}</a>
        {/each}
        {#if pluginNav.length}
          <div class="mt-3 px-3 pb-1 text-xs uppercase tracking-wide text-slate-500">Plugins</div>
          {#each pluginNav as n}
            <a href={'#' + n.href} class="rounded px-3 py-1.5 hover:bg-slate-800 {active(n.href) ? 'bg-slate-800 text-white' : ''}">{n.title}</a>
          {/each}
        {/if}
      </nav>
    </aside>
    <div class="flex min-w-0 flex-1 flex-col">
      <header class="flex items-center justify-end gap-3 border-b bg-white px-6 py-2 text-sm">
        <span class="text-slate-600">{session.user.email}</span>
        <button class="btn" onclick={async () => { await logout(); go('/'); }}>Sign out</button>
      </header>
      <main class="min-w-0 flex-1 p-6">
        {#if route.path === '/'}<Dashboard />
        {:else if seg[0] === 'content-types'}<ContentTypes />
        {:else if seg[0] === 'content' && seg[1] && seg[2]}{#key seg[1] + seg[2]}<ContentEditor type={seg[1]} id={seg[2]} />{/key}
        {:else if seg[0] === 'content'}<ContentList type={seg[1] || ''} />
        {:else if seg[0] === 'blog'}<Blog />
        {:else if seg[0] === 'media'}<Media />
        {:else if seg[0] === 'themes'}<Themes />
        {:else if seg[0] === 'theme-editor'}<ThemeEditor />
        {:else if seg[0] === 'plugins'}<Plugins />
        {:else if seg[0] === 'users'}<Users />
        {:else if seg[0] === 'roles'}<Roles />
        {:else if seg[0] === 'settings'}<Settings />
        {:else if seg[0] === 'audit'}<AuditLogs />
        {:else if seg[0] === 'plugin'}<PluginPage />
        {:else}<div class="card">Page not found.</div>{/if}
      </main>
    </div>
  </div>
{/if}
