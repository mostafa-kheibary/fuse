<script lang="ts">
  import { api, type AuditEntry } from '../lib/api';
  import { loader, route, setQuery, fmtDate } from '../lib/state.svelte';
  import { describeAction, ACTION_GROUPS, shortId } from '../lib/format';
  import PageHeader from '../components/PageHeader.svelte';
  import Loadable from '../components/Loadable.svelte';
  import Pagination from '../components/Pagination.svelte';
  import Icon from '../components/Icon.svelte';

  const SIZE = 50;
  const action = $derived(route.query.get('action') ?? '');
  const page = $derived(Math.max(0, Number(route.query.get('page') ?? 1) - 1));
  const L = loader(() => api.audit.list({ limit: SIZE, offset: page * SIZE, action: action || undefined }), [] as AuditEntry[], { lazy: true });
  $effect(() => { void route.query.toString(); L.reload(); });
  const hasDetails = (d: any) => d && typeof d === 'object' && Object.keys(d).length > 0;
  const fmtVal = (v: any) => (typeof v === 'string' ? v : JSON.stringify(v));
</script>

<PageHeader title="Audit log" description="A record of sign-ins and changes, newest first. Entries cannot be edited." />

<div class="mb-5 flex flex-wrap items-end gap-3">
  <div>
    <label class="label-sm mb-1 block" for="a-filter">Show</label>
    <select id="a-filter" class="control control-sm w-auto" value={action} onchange={(e) => setQuery({ action: (e.target as HTMLSelectElement).value, page: undefined })}>
      <option value="">All activity</option>
      {#each ACTION_GROUPS as g (g.value)}<option value={g.value}>{g.label}</option>{/each}
    </select>
  </div>
</div>

<Loadable s={L.s} what="the audit log" onretry={L.reload} empty={!L.s.data.length}
  emptyTitle={action ? 'No activity of this kind.' : 'Nothing has been recorded yet.'} emptyBody={action ? 'Choose All activity to see everything.' : 'Sign-ins and changes are recorded here as they happen.'}>
  <table class="ruled stack">
    <thead><tr><th scope="col">When</th><th scope="col">Who</th><th scope="col">What</th><th scope="col">Target</th></tr></thead>
    <tbody>
      {#each L.s.data as l (l.id)}
        <tr>
          <td data-label="When" class="whitespace-nowrap">{fmtDate(l.created_at)}</td>
          <td data-label="Who" class="break-all">{l.user_email ?? (l.user_id ? shortId(l.user_id) : 'System')}</td>
          <td class="cell-primary" data-label="What">
            {#if hasDetails(l.details)}
              <details>
                <summary class="inline-flex min-h-7 items-center gap-1 font-medium hover:underline"><Icon name="chevron" size={12} class="chev text-muted" />{describeAction(l.action)}</summary>
                <dl class="mt-1 grid grid-cols-[auto_1fr] gap-x-3 gap-y-0.5 pl-4">
                  {#each Object.entries(l.details) as [k, v]}<dt class="text-muted">{k}</dt><dd class="mono break-all">{fmtVal(v)}</dd>{/each}
                </dl>
              </details>
            {:else}<span class="font-medium">{describeAction(l.action)}</span>{/if}
            <div class="mono text-muted">{l.action}</div>
          </td>
          <td data-label="Target">{#if l.entity}{l.entity.replace(/_/g, ' ')} {#if l.entity_id}<span class="mono text-muted" title={l.entity_id}>{shortId(l.entity_id)}</span>{/if}{/if}</td>
        </tr>
      {/each}
    </tbody>
  </table>
  <Pagination {page} size={SIZE} count={L.s.data.length} onpage={(p) => setQuery({ page: p + 1 })} />
</Loadable>

<style>
  details[open] :global(.chev) { transform: rotate(90deg); }
  summary { list-style: none; }
  summary::-webkit-details-marker { display: none; }
</style>
