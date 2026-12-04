<script lang="ts">
  import { api, type User } from '../lib/api';
  import { act, loader } from '../lib/state.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import DataState from '../components/DataState.svelte';
  import Modal from '../components/Modal.svelte';

  let search = $state('');
  const L = loader(async () => (await api.users.list({ q: search })).items, [] as User[]);
  const R = loader(async () => (await api.roles.list()).items, [] as any[]);
  let edit = $state<any>(null);
  const rname = (r: any) => (typeof r === 'string' ? r : r.name);
  function open(u?: User) { edit = u ? { ...u, roles: (u.roles || []).map(rname), password: '' } : { email: '', name: '', password: '', roles: [], active: true, _new: true }; }
  async function save() {
    const b: any = { email: edit.email, name: edit.name, roles: edit.roles, active: edit.active };
    if (edit.password) b.password = edit.password;
    const r = await act(() => (edit._new ? api.users.create(b) : api.users.update(edit.id, b)), 'User saved');
    if (r !== undefined) { edit = null; L.reload(); }
  }
  async function remove(u: User) { if (confirm('Delete ' + u.email + '?') && (await act(() => api.users.remove(u.id), 'Deleted')) !== undefined) L.reload(); }
  function toggle(n: string) { edit.roles = edit.roles.includes(n) ? edit.roles.filter((x: string) => x !== n) : [...edit.roles, n]; }
</script>
<PageHeader title="Users"><input class="input !w-48" placeholder="Search…" bind:value={search} onchange={L.reload} /><button class="btn btn-primary" onclick={() => open()}>New user</button></PageHeader>
<DataState loading={L.s.loading} error={L.s.error} missing={L.s.missing} empty={!L.s.data.length} onretry={L.reload}>
  <div class="card overflow-auto p-0"><table class="w-full"><thead class="border-b bg-slate-50"><tr><th class="th">Email</th><th class="th">Name</th><th class="th">Roles</th><th class="th">Status</th><th></th></tr></thead>
    <tbody>{#each L.s.data as u (u.id)}<tr class="border-b last:border-0">
      <td class="td">{u.email}</td><td class="td">{u.name || u.display_name || ''}</td>
      <td class="td">{#each u.roles || [] as r}<span class="badge mr-1">{rname(r)}</span>{/each}</td>
      <td class="td">{(u.active ?? u.is_active) === false ? 'Disabled' : 'Active'}</td>
      <td class="td text-right"><button class="btn" onclick={() => open(u)}>Edit</button> <button class="btn" onclick={() => remove(u)}>Delete</button></td></tr>{/each}</tbody></table></div>
</DataState>
{#if edit}
  <Modal title={edit._new ? 'New user' : 'Edit user'} onclose={() => (edit = null)}>
    <div class="space-y-3">
      <div><label class="label" for="ue">Email</label><input id="ue" class="input" bind:value={edit.email} /></div>
      <div><label class="label" for="un">Name</label><input id="un" class="input" bind:value={edit.name} /></div>
      <div><label class="label" for="up">Password {edit._new ? '' : '(leave blank to keep)'}</label><input id="up" class="input" type="password" bind:value={edit.password} /></div>
      <div><span class="label">Roles</span><div class="flex flex-wrap gap-2">{#each R.s.data as r}<label class="inline-flex items-center gap-1 text-sm"><input type="checkbox" checked={edit.roles.includes(r.name)} onchange={() => toggle(r.name)} />{r.name}</label>{/each}</div></div>
      <label class="inline-flex items-center gap-2 text-sm"><input type="checkbox" bind:checked={edit.active} /> Active</label>
      <div class="flex justify-end gap-2"><button class="btn" onclick={() => (edit = null)}>Cancel</button><button class="btn btn-primary" onclick={save}>Save</button></div>
    </div>
  </Modal>
{/if}
