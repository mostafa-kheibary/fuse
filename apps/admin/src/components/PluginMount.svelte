<script lang="ts">
  import { mount, unmount } from 'svelte';
  import { api, request, pluginPath, type PluginApiClient } from '../lib/api';
  import { notify, session, can } from '../lib/state.svelte';

  let { component, pluginId: pid, props = {}, onfail }: { component: string; pluginId?: string; props?: Record<string, any>; onfail?: (e: string) => void } = $props();
  let el: HTMLDivElement;
  let error = $state('');
  let loading = $state(true);

  // docs/plugin-api.md documents notify(message, kind); the host historically passed notify(kind, message).
  // Accept both orders so either kind of plugin shows its message correctly.
  const KINDS = ['success', 'error', 'info'];
  function pluginNotify(a: string, b: string) {
    if (KINDS.includes(a)) notify(a as 'success' | 'error' | 'info', b);
    else notify((KINDS.includes(b) ? b : 'info') as 'success' | 'error' | 'info', a);
  }

  function makeClient(pluginId: string): PluginApiClient {
    return {
      pluginId,
      get: (p) => request('GET', pluginPath(pluginId, p)),
      post: (p, b) => request('POST', pluginPath(pluginId, p), b ?? {}),
      put: (p, b) => request('PUT', pluginPath(pluginId, p), b ?? {}),
      del: (p) => request('DELETE', pluginPath(pluginId, p)),
      delete: (p) => request('DELETE', pluginPath(pluginId, p)),
      core: api, notify: pluginNotify, user: session.user, can
    };
  }

  $effect(() => {
    const [pluginId, name] = component.includes(':') ? component.split(':') : [pid || '', component];
    let handle: any; let cancelled = false;
    loading = true; error = '';
    (async () => {
      try {
        const url = `/plugin-assets/${pluginId}/admin/${name}.js`;
        const mod = await import(/* @vite-ignore */ url);
        if (cancelled) return;
        const api2 = makeClient(pluginId);
        const p = { ...props, api: api2, pluginId };
        el.innerHTML = '';
        if (typeof mod.mount === 'function') handle = mod.mount(el, p);
        else if (typeof mod.default === 'function') {
          try { handle = { svelte: mount(mod.default, { target: el, props: p }) }; }
          catch { el.innerHTML = ''; handle = mod.default(el, p); }
        } else throw new Error('Module has no default export');
      } catch (e) {
        error = (e as Error).message; onfail?.(error);
      } finally { loading = false; }
    })();
    return () => {
      cancelled = true;
      try {
        if (handle?.svelte) unmount(handle.svelte);
        else if (typeof handle === 'function') handle();
        else if (handle?.destroy) handle.destroy();
        else if (handle?.$destroy) handle.$destroy();
      } catch { /* ignore */ }
    };
  });
</script>
{#if loading}<p class="py-4 text-muted" role="status">Loading the plugin screen</p>{/if}
{#if error}<p class="py-4 text-danger" role="alert">The plugin screen <span class="mono">{component}</span> could not be loaded: {error}. Check that the plugin is active and ships <span class="mono">assets/admin/{component.split(':').pop()}.js</span>.</p>{/if}
<div bind:this={el}></div>
