<script lang="ts">
  // Donut with a legend; the legend carries every value so the chart is never the only way to read it.
  const palette = ['#6366f1', '#0ea5e9', '#8b5cf6', '#14b8a6', '#22c55e', '#f59e0b', '#ec4899', '#64748b'];
  let { slices, label, centerLabel = 'Total' }: { slices: { label: string; value: number; href?: string }[]; label: string; centerLabel?: string } = $props();
  const total = $derived(slices.reduce((n, s) => n + s.value, 0));
  const r = 70, sw = 22, c = 2 * Math.PI * r, gap = 3;
  const arcs = $derived.by(() => {
    let off = 0;
    return slices.map((s, i) => {
      const len = total ? (s.value / total) * c : 0;
      const a = { ...s, color: palette[i % palette.length], dash: Math.max(0, len - (slices.length > 1 ? gap : 0)), off };
      off += len;
      return a;
    });
  });
</script>

<div class="flex flex-col items-center gap-6 sm:flex-row sm:items-center">
  <svg width="180" height="180" viewBox="0 0 180 180" role="img" aria-label="{label}: {slices.map((s) => `${s.label} ${s.value}`).join(', ')}" class="shrink-0">
    <circle cx="90" cy="90" {r} fill="none" stroke="var(--hover)" stroke-width={sw} />
    {#each arcs as a, i (i)}
      {#if a.dash > 0}
        <circle cx="90" cy="90" {r} fill="none" stroke={a.color} stroke-width={sw} stroke-dasharray="{a.dash} {c}" stroke-dashoffset={-a.off} transform="rotate(-90 90 90)" />
      {/if}
    {/each}
    <text x="90" y="86" text-anchor="middle" class="fill-ink text-[26px] font-bold">{total}</text>
    <text x="90" y="106" text-anchor="middle" class="fill-muted text-[12px]">{centerLabel}</text>
  </svg>
  <ul class="w-full min-w-0 flex-1 space-y-2">
    {#each arcs as a, i (i)}
      <li class="flex items-center gap-2.5 text-[14px]">
        <span class="h-2.5 w-2.5 shrink-0 rounded-[3px]" style="background: {a.color}"></span>
        {#if a.href}<a href={a.href} class="min-w-0 flex-1 truncate text-ink no-underline hover:underline">{a.label}</a>{:else}<span class="min-w-0 flex-1 truncate">{a.label}</span>{/if}
        <span class="tnum font-medium">{a.value}</span>
        <span class="tnum w-10 text-right text-dense text-muted">{total ? Math.round((a.value / total) * 100) : 0}%</span>
      </li>
    {/each}
  </ul>
</div>
