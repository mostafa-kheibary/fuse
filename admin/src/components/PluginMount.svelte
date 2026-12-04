<script lang="ts">
  import { mount, unmount } from 'svelte';
  import { api, request, pluginPath, type PluginApiClient } from '../lib/api';
  import { notify, session, can } from '../lib/state.svelte';

  let { component, pluginId: pid, props = {}, onfail }: { component: string; pluginId?: string; props?: Record<string, any>; onfail?: (e: string) => void } = $props();
  let el: HTMLDivElement;
  let error = $state('');
  let loading = $state(true);

  function makeClient(pluginId: string): PluginApiClient {
    return {
      pluginId,
      get: (p) => request('GET', pluginPath(pluginId, p)),
      post: (p, b) => request('POST', pluginPath(pluginId, p), b ?? {}),
      put: (p, b) => request('PUT', pluginPath(pluginId, p), b ?? {}),
      del: (p) => request('DELETE', pluginPath(pluginId, p)),
      delete: (p) => request('DELETE', pluginPath(pluginId, p)),
      core: api, notify, user: session.user, can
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
{#if loading}<p class="text-sm text-slate-500">Loading plugin component…</p>{/if}
{#if error}<p class="text-sm text-red-700">Could not load {component}: {error}</p>{/if}
<div bind:this={el}></div>
