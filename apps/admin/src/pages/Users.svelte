<script lang="ts">
  import { api, type User, type Role } from '../lib/api';
  import { act, loader, can, session, confirmAction, errMsg, notify, fmtDate } from '../lib/state.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import Loadable from '../components/Loadable.svelte';
  import Dialog from '../components/Dialog.svelte';
  import Field from '../components/Field.svelte';
  import Switch from '../components/Switch.svelte';
  import Status from '../components/Status.svelte';
  import Pagination from '../components/Pagination.svelte';

  const SIZE = 50;
  let page = $state(0);
  const L = loader(() => api.users.list({ limit: SIZE, offset: page * SIZE }), [] as User[]);
  const canRoles = can('roles.manage');
  const R = loader(() => api.roles.list(), [] as Role[], { lazy: !canRoles });
  const write = can('users.write');
  let filter = $state('');
  const shown = $derived(L.s.data.filter((u) => !filter || (u.email + ' ' + (u.display_name ?? '')).toLowerCase().includes(filter.toLowerCase())));
  const me = $derived(session.user?.id);

  type Edit = { id?: string; email: string; display_name: string; password: string; roles: string[]; active: boolean; origRoles: string[] };
  let edit = $state<Edit | null>(null);
  let errors = $state<Record<string, string>>({});
  let busy = $state(false);
  function open(u?: User) {
    errors = {};
    edit = u ? { id: u.id, email: u.email, display_name: u.display_name ?? '', password: '', roles: [...u.roles], origRoles: [...u.roles], active: u.active }
             : { email: '', display_name: '', password: '', roles: ['author'], origRoles: [], active: true };
  }
  async function save(e: SubmitEvent) {
    e.preventDefault();
    if (!edit) return;
    errors = {};
    if (!/^\S+@\S+$/.test(edit.email)) errors.email = 'Enter an email address, like name@example.com.';
    if ((!edit.id || edit.password) && edit.password.length < 8) errors.password = 'Use at least 8 characters.';
    if (Object.keys(errors).length) return;
    busy = true;
    try {
      if (!edit.id) {
        await api.users.create({ email: edit.email.trim(), password: edit.password, display_name: edit.display_name.trim(), roles: edit.roles });
        notify('success', `Created ${edit.email}`);
      } else {
        const b: any = { email: edit.email.trim(), display_name: edit.display_name.trim() };
        if (edit.id !== me) b.active = edit.active;
        if (edit.password) b.password = edit.password;
        await api.users.update(edit.id, b);
        if (canRoles && JSON.stringify([...edit.roles].sort()) !== JSON.stringify([...edit.origRoles].sort())) await api.users.setRoles(edit.id, edit.roles);
        notify('success', `Saved ${edit.email}`);
      }
      edit = null; L.reload();
    } catch (err) { errors = { form: errMsg(err) }; } finally { busy = false; }
  }
  async function setActive(u: User, active: boolean) {
    if (!active && !(await confirmAction({ title: `Deactivate ${u.email}?`, body: 'They are signed out everywhere and cannot sign in until reactivated. Their content stays.', confirm: 'Deactivate user', danger: true }))) return;
    if ((await act(() => api.users.update(u.id, { active }), active ? `Reactivated ${u.email}` : `Deactivated ${u.email}`)) !== undefined) L.reload();
  }
  async function remove(u: User) {
    if (!(await confirmAction({ title: `Delete ${u.email}?`, body: 'The account is removed for good. Content they wrote stays, without an author. To keep the account but block sign-in, deactivate it instead.', confirm: 'Delete user', danger: true }))) return;
    if ((await act(() => api.users.remove(u.id), `Deleted ${u.email}`)) !== undefined) L.reload();
  }
</script>

<PageHeader title="Users" description="People who can sign in to this admin. What each person can do comes from their roles.">
  {#if write}<button type="button" class="btn btn-primary" onclick={() => open()}>Add user</button>{/if}
</PageHeader>

<div class="mb-5 max-w-[320px]">
  <label class="label-sm mb-1 block" for="u-filter">Find a user</label>
  <input id="u-filter" type="search" class="control control-sm" placeholder="Name or email" bind:value={filter} />
</div>

<Loadable s={L.s} what="users" onretry={L.reload} empty={!shown.length}
  emptyTitle={filter ? 'No user matches that name or email.' : 'No users on this page.'} emptyBody={filter ? 'Check the spelling, or clear the search.' : ''}>
  <table class="ruled stack">
    <thead><tr><th scope="col">Person</th><th scope="col">Roles</th><th scope="col">Status</th><th scope="col">Added</th><th scope="col"><span class="sr-only">Actions</span></th></tr></thead>
    <tbody>
      {#each shown as u (u.id)}
        <tr>
          <td class="cell-primary" data-label="Person"><span class="font-medium">{u.display_name || u.email}</span>{#if u.id === me}<span class="meta">{' '}(you)</span>{/if}{#if u.display_name}<div class="meta break-all">{u.email}</div>{/if}</td>
          <td data-label="Roles">{u.roles.length ? u.roles.join(', ') : 'No role'}</td>
          <td data-label="Status"><Status value={u.active ? 'active' : 'deactivated'} /></td>
          <td data-label="Added" class="whitespace-nowrap">{fmtDate(u.created_at, false)}</td>
          <td class="cell-actions">
            {#if write}
              <button type="button" class="btn btn-quiet btn-sm" onclick={() => open(u)} aria-label="Edit {u.email}">Edit</button>
              {#if u.id !== me}
                <button type="button" class="btn btn-quiet btn-sm" onclick={() => setActive(u, !u.active)} aria-label="{u.active ? 'Deactivate' : 'Reactivate'} {u.email}">{u.active ? 'Deactivate' : 'Reactivate'}</button>
                <button type="button" class="btn btn-quiet btn-sm is-danger" onclick={() => remove(u)} aria-label="Delete {u.email}">Delete</button>
              {/if}
            {/if}
          </td>
        </tr>
      {/each}
    </tbody>
  </table>
  <Pagination {page} size={SIZE} count={L.s.data.length} onpage={(p) => { page = p; L.reload(); }} />
</Loadable>

{#if edit}
  <Dialog title={edit.id ? `Edit ${edit.email}` : 'Add user'} dismissable={false} onclose={() => (edit = null)}>
    <form id="user-form" class="space-y-5" onsubmit={save} novalidate>
      <Field label="Email" required error={errors.email}>{#snippet children({ id, describedby, invalid })}<input {id} aria-describedby={describedby} aria-invalid={invalid} type="email" autocomplete="off" class="control" bind:value={edit!.email} />{/snippet}</Field>
      <Field label="Display name" hint="Shown as the author of their content.">{#snippet children({ id, describedby })}<input {id} aria-describedby={describedby} class="control" bind:value={edit!.display_name} />{/snippet}</Field>
      <Field label={edit.id ? 'New password' : 'Password'} required={!edit.id} hint={edit.id ? 'Leave empty to keep the current password.' : 'At least 8 characters. Share it with the person safely; they can change it after signing in.'} error={errors.password}>
        {#snippet children({ id, describedby, invalid })}<input {id} aria-describedby={describedby} aria-invalid={invalid} type="password" autocomplete="new-password" class="control" bind:value={edit!.password} />{/snippet}
      </Field>
      {#if canRoles || !edit.id}
        <fieldset>
          <legend class="field-label">Roles</legend>
          {#if canRoles}
            <ul class="space-y-2">
              {#each R.s.data as r (r.id)}
                <li><label class="flex items-start gap-3"><input type="checkbox" class="mt-0.5" value={r.name} bind:group={edit.roles} /><span><span class="font-medium">{r.name}</span>{#if r.description}<span class="block text-muted">{r.description}</span>{/if}</span></label></li>
              {/each}
            </ul>
          {:else}<p class="meta">New users get the author role. Changing roles needs the roles.manage permission.</p>{/if}
        </fieldset>
      {/if}
      {#if edit.id && edit.id !== me}<Switch label="Can sign in" hint="Turn off to deactivate the account without deleting it." bind:checked={edit.active} />{/if}
      {#if errors.form}<p class="field-error" role="alert">{errors.form}</p>{/if}
    </form>
    {#snippet footer()}
      <button type="button" class="btn" onclick={() => (edit = null)}>Cancel</button>
      <button type="submit" form="user-form" class="btn btn-primary" disabled={busy}>{edit?.id ? 'Save user' : 'Add user'}</button>
    {/snippet}
  </Dialog>
{/if}
