<script lang="ts">
  import { api, type Role, type Permission } from '../lib/api';
  import { act, loader, confirmAction, errMsg, notify, guardLeave, plural } from '../lib/state.svelte';
  import { onMount } from 'svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import Loadable from '../components/Loadable.svelte';
  import Field from '../components/Field.svelte';
  import StateView from '../components/StateView.svelte';

  // Left: roles. Right: the selected role's permissions as a checklist grouped by area.
  const L = loader(() => api.roles.list(), [] as Role[]);
  const P = loader(() => api.permissions.list(), [] as Permission[]);
  let sel = $state<{ id?: string; name: string; description: string; system: boolean; permissions: string[] } | null>(null);
  let orig = $state('');
  const dirty = $derived(!!sel && JSON.stringify(sel) !== orig);
  let filter = $state('');
  let error = $state('');
  let busy = $state(false);
  onMount(() => guardLeave(() => dirty));

  const AREAS: Record<string, string> = {
    admin: 'Admin', users: 'Users', roles: 'Roles', content: 'Content', content_types: 'Content types', taxonomy: 'Categories and tags',
    media: 'Media', settings: 'Settings', plugins: 'Plugins', themes: 'Themes', audit: 'Audit log', jobs: 'Background jobs'
  };
  const groups = $derived.by(() => {
    const g: Record<string, Permission[]> = {};
    const f = filter.toLowerCase();
    for (const p of P.s.data) if (!f || p.name.includes(f) || (p.description ?? '').toLowerCase().includes(f)) (g[p.name.split('.')[0]] ||= []).push(p);
    return Object.entries(g);
  });
  const locked = $derived(sel?.name === 'administrator');

  async function pick(r: Role) {
    if (dirty && !(await confirmAction({ title: 'Discard changes to this role?', body: 'You changed permissions that are not saved yet.', confirm: 'Discard changes', danger: true }))) return;
    sel = { id: r.id, name: r.name, description: r.description ?? '', system: !!r.system, permissions: [...r.permissions] };
    orig = JSON.stringify(sel); error = '';
  }
  function startNew() { sel = { name: '', description: '', system: false, permissions: ['admin.access'] }; orig = ''; error = ''; }
  function toggleGroup(ps: Permission[], on: boolean) {
    if (!sel) return;
    const names = ps.map((p) => p.name);
    sel.permissions = on ? [...new Set([...sel.permissions, ...names])] : sel.permissions.filter((x) => !names.includes(x));
  }
  async function save(e: SubmitEvent) {
    e.preventDefault();
    if (!sel) return;
    error = '';
    if (!sel.id && !/^[a-z0-9_-]+$/.test(sel.name)) { error = 'Role names use lowercase letters, digits, - and _ only, for example "reviewer".'; return; }
    busy = true;
    try {
      if (sel.id) await api.roles.update(sel.id, { description: sel.description, permissions: sel.permissions });
      else await api.roles.create({ name: sel.name, description: sel.description, permissions: sel.permissions });
      notify('success', `Saved the ${sel.name} role`);
      orig = JSON.stringify(sel);
      await L.reload();
      const r = L.s.data.find((x) => x.name === sel!.name);
      if (r) { sel = { id: r.id, name: r.name, description: r.description ?? '', system: !!r.system, permissions: [...r.permissions] }; orig = JSON.stringify(sel); }
    } catch (err) { error = errMsg(err); } finally { busy = false; }
  }
  async function remove() {
    if (!sel?.id) return;
    const name = sel.name;
    if (!(await confirmAction({ title: `Delete the ${name} role?`, body: 'People who have it lose the permissions it grants. Their accounts stay.', confirm: 'Delete role', danger: true }))) return;
    if ((await act(() => api.roles.remove(sel!.id!), `Deleted the ${name} role`)) !== undefined) { sel = null; orig = ''; L.reload(); }
  }
</script>

<PageHeader title="Roles and permissions" description="A role is a named set of permissions. Give people roles on the Users page.">
  <button type="button" class="btn btn-primary" onclick={startNew}>New role</button>
</PageHeader>

<div class="grid gap-x-10 gap-y-8 lg:grid-cols-[260px_minmax(0,1fr)]">
  <div class="min-w-0">
    <Loadable s={L.s} what="roles" onretry={L.reload} compact empty={!L.s.data.length} emptyTitle="No roles yet." emptyBody="Create a role to group permissions.">
      <ul class="border-t border-rule" aria-label="Roles">
        {#each L.s.data as r (r.id)}
          {@const on = sel?.id === r.id}
          <li class="border-b border-rule">
            <button type="button" aria-current={on ? 'true' : undefined} class="relative block w-full px-3 py-2.5 text-left hover:bg-hover {on ? 'bg-hover' : ''}" onclick={() => pick(r)}>
              {#if on}<span class="absolute top-2 bottom-2 left-0 w-[2px] bg-accent" aria-hidden="true"></span>{/if}
              <span class="block {on ? 'font-semibold' : 'font-medium'}">{r.name}{#if r.system}<span class="meta font-normal">{' · '}built in</span>{/if}</span>
              <span class="meta block">{r.name === 'administrator' ? 'Every permission' : plural(r.permissions.length, 'permission')}</span>
            </button>
          </li>
        {/each}
      </ul>
    </Loadable>
  </div>

  <div class="min-w-0">
    {#if !sel}
      <StateView kind="empty" compact title="Choose a role to see and change its permissions." body="Or create a new role for a group of people who need the same access." />
    {:else}
      <form onsubmit={save} class="space-y-6">
        <div class="grid gap-4 sm:grid-cols-[minmax(0,240px)_minmax(0,1fr)]">
          <Field label="Name" hint={sel.id ? 'Role names cannot be changed.' : 'Lowercase, for example "reviewer".'} required>
            {#snippet children({ id, describedby })}<input {id} aria-describedby={describedby} class="control mono" bind:value={sel!.name} disabled={!!sel!.id} />{/snippet}
          </Field>
          <Field label="Description">{#snippet children({ id })}<input {id} class="control" bind:value={sel!.description} disabled={locked} />{/snippet}</Field>
        </div>

        {#if locked}
          <p class="border-y border-rule py-3">The administrator role always holds every permission, including ones plugins add later. It cannot be changed.</p>
        {:else}
          <div>
            <div class="section-title flex flex-wrap items-end justify-between gap-3">
              <h2>Permissions <span class="font-sans text-dense text-muted">{sel.permissions.length} of {P.s.data.length} granted</span></h2>
              <div class="font-sans">
                <label class="sr-only" for="perm-filter">Filter permissions</label>
                <input id="perm-filter" type="search" class="control control-sm w-[220px]" placeholder="Filter permissions" bind:value={filter} />
              </div>
            </div>
            <Loadable s={P.s} what="permissions" onretry={P.reload} compact empty={!groups.length} emptyTitle="No permission matches that filter." emptyBody="Clear the filter to see all permissions.">
              <div class="mt-2 grid gap-x-10 md:grid-cols-2">
                {#each groups as [area, ps] (area)}
                  {@const all = ps.every((p) => sel?.permissions.includes(p.name))}
                  <fieldset class="relative border-b border-rule py-4">
                    <legend class="label-sm float-left mb-2 flex min-h-[30px] items-center">{AREAS[area] ?? area}</legend>
                    <button type="button" class="btn btn-quiet btn-sm absolute top-4 right-0" onclick={() => toggleGroup(ps, !all)} aria-label="{all ? 'Clear all' : 'Select all'} {AREAS[area] ?? area} permissions">{all ? 'Clear all' : 'Select all'}</button>
                    <ul class="clear-both space-y-1.5">
                      {#each ps as p (p.name)}
                        <li><label class="flex items-start gap-3"><input type="checkbox" class="mt-0.5" value={p.name} bind:group={sel.permissions} />
                          <span class="min-w-0"><span class="block">{p.description || p.name}</span><span class="mono text-muted">{p.name}</span></span></label></li>
                      {/each}
                    </ul>
                  </fieldset>
                {/each}
              </div>
            </Loadable>
          </div>
        {/if}
        {#if error}<p class="field-error" role="alert">{error}</p>{/if}
        {#if !locked}
          <div class="flex flex-wrap items-center gap-2">
            <button class="btn btn-primary" disabled={busy || (!!sel.id && !dirty)}>{sel.id ? 'Save role' : 'Create role'}</button>
            {#if dirty}<span class="text-dense font-medium text-warning" role="status">Unsaved changes</span>{/if}
            {#if sel.id && !sel.system}<button type="button" class="btn btn-quiet is-danger ml-auto" onclick={remove}>Delete role</button>{/if}
            {#if sel.system}<span class="meta ml-auto">Built-in roles cannot be deleted.</span>{/if}
          </div>
        {/if}
      </form>
    {/if}
  </div>
</div>
