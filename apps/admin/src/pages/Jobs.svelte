<script lang="ts">
  import { api, type Job } from '../lib/api';
  import { act, loader, fmtDate, confirmAction } from '../lib/state.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import Loadable from '../components/Loadable.svelte';
  import Status from '../components/Status.svelte';
  import Pagination from '../components/Pagination.svelte';

  const SIZE = 50;
  let page = $state(0);
  const L = loader(() => api.jobs.list({ limit: SIZE, offset: page * SIZE }), [] as Job[]);
  async function cancel(j: Job) {
    if (!(await confirmAction({ title: `Cancel the ${j.kind} job?`, body: 'It will not run. A job that already started finishes its current attempt.', confirm: 'Cancel job', cancel: 'Keep job', danger: true }))) return;
    if ((await act(() => api.jobs.cancel(j.id), 'Job cancelled')) !== undefined) L.reload();
  }
</script>

<PageHeader title="Background jobs" description="Work queued by the site and by plugins, such as scheduled publishing and plugin cron jobs.">
  <button type="button" class="btn" onclick={L.reload}>Refresh</button>
</PageHeader>

<Loadable s={L.s} what="jobs" onretry={L.reload} empty={!L.s.data.length} emptyTitle="No jobs have been queued." emptyBody="Jobs appear here when a plugin schedules work or the site queues a task.">
  <table class="ruled stack">
    <thead><tr><th scope="col">Job</th><th scope="col">Status</th><th scope="col">Runs</th><th scope="col">Attempts</th><th scope="col"><span class="sr-only">Actions</span></th></tr></thead>
    <tbody>
      {#each L.s.data as j (j.id)}
        <tr>
          <td class="cell-primary" data-label="Job"><span class="mono">{j.kind}</span>{#if j.plugin_id}<div class="meta">Plugin {j.plugin_id}</div>{/if}
            {#if j.last_error}<div class="mt-1 break-words text-danger">{j.last_error}</div>{/if}</td>
          <td data-label="Status"><Status value={j.status} /></td>
          <td data-label="Runs" class="whitespace-nowrap">{fmtDate(j.run_at)}{#if j.finished_at}<div class="meta">Finished {fmtDate(j.finished_at)}</div>{/if}</td>
          <td data-label="Attempts">{j.attempts} of {j.max_attempts}</td>
          <td class="cell-actions">{#if j.status === 'pending' || j.status === 'queued'}<button type="button" class="btn btn-quiet btn-sm is-danger" onclick={() => cancel(j)}>Cancel</button>{/if}</td>
        </tr>
      {/each}
    </tbody>
  </table>
  <Pagination {page} size={SIZE} count={L.s.data.length} onpage={(p) => { page = p; L.reload(); }} />
</Loadable>
