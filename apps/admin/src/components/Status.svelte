<script lang="ts" module>
  // A real state, shown as text plus a shape so it never relies on colour alone.
  //   filled disc  = live / healthy      (published, active, ok)
  //   half disc    = waiting on a time    (scheduled, pending, running)
  //   ring         = not live             (draft, inactive)
  //   square       = put away             (archived, deactivated, cancelled)
  //   triangle     = needs attention      (failing, not built, failed)
  export type Tone = 'live' | 'waiting' | 'idle' | 'away' | 'problem';
  const map: Record<string, [Tone, string]> = {
    published: ['live', 'Published'], scheduled: ['waiting', 'Scheduled'], draft: ['idle', 'Draft'], archived: ['away', 'Archived'],
    active: ['live', 'Active'], inactive: ['idle', 'Inactive'], available: ['idle', 'Not installed'],
    ok: ['live', 'Healthy'], degraded: ['problem', 'Degraded'], failing: ['problem', 'Failing'], failed: ['problem', 'Failed'],
    deactivated: ['away', 'Deactivated'], pending: ['waiting', 'Pending'], running: ['waiting', 'Running'],
    completed: ['live', 'Completed'], done: ['live', 'Done'], cancelled: ['away', 'Cancelled'], unbuilt: ['problem', 'Not built']
  };
</script>
<script lang="ts">
  let { value, label = '', tone: toneProp }: { value: string; label?: string; tone?: Tone } = $props();
  const entry = $derived(map[value] ?? (['idle', value.charAt(0).toUpperCase() + value.slice(1)] as [Tone, string]));
  const tone = $derived(toneProp ?? entry[0]);
  const text = $derived(label || entry[1]);
  const pill = $derived(
    tone === 'live' ? 'border-success/25 bg-success/10 text-success' : tone === 'waiting' ? 'border-warning/25 bg-warning/10 text-warning'
    : tone === 'problem' ? 'border-danger/25 bg-danger/10 text-danger' : 'border-rule bg-hover text-ink'
  );
  const color = $derived(tone === 'live' ? 'text-success' : tone === 'waiting' ? 'text-warning' : tone === 'problem' ? 'text-danger' : 'text-muted');
</script>
<span class="inline-flex items-center gap-1.5 rounded-full border px-2 py-0.5 text-[12px] leading-5 font-medium whitespace-nowrap {pill}">
  <svg width="8" height="8" viewBox="0 0 10 10" aria-hidden="true" class="shrink-0 {color}">
    {#if tone === 'live'}<circle cx="5" cy="5" r="4.25" fill="currentColor" />
    {:else if tone === 'waiting'}<circle cx="5" cy="5" r="4" fill="none" stroke="currentColor" stroke-width="1.5" /><path d="M5 1a4 4 0 010 8z" fill="currentColor" />
    {:else if tone === 'away'}<rect x="1.25" y="1.25" width="7.5" height="7.5" rx="1" fill="none" stroke="currentColor" stroke-width="1.5" />
    {:else if tone === 'problem'}<path d="M5 .8L9.4 9H.6z" fill="currentColor" />
    {:else}<circle cx="5" cy="5" r="4" fill="none" stroke="currentColor" stroke-width="1.5" />{/if}
  </svg>{text}
</span>
