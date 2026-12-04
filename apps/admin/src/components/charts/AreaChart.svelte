<script lang="ts">
  // Single-series area chart sized to its container. Hover or focus shows the value for a point.
  let { points, height = 260, label, unit = '' }: { points: { label: string; value: number }[]; height?: number; label: string; unit?: string } = $props();

  let width = $state(600);
  let hover = $state<number | null>(null);
  const pad = { top: 12, right: 12, bottom: 28, left: 32 };
  const max = $derived(Math.max(4, ...points.map((p) => p.value)));
  const ticks = $derived.by(() => {
    const step = Math.max(1, Math.ceil(max / 4));
    return Array.from({ length: Math.floor(max / step) + 1 }, (_, i) => i * step);
  });
  const top = $derived(ticks[ticks.length - 1] || 1);
  const innerW = $derived(Math.max(10, width - pad.left - pad.right));
  const innerH = $derived(height - pad.top - pad.bottom);
  const x = (i: number) => pad.left + (points.length < 2 ? innerW / 2 : (i / (points.length - 1)) * innerW);
  const y = (v: number) => pad.top + innerH - (v / top) * innerH;
  const line = $derived(points.map((p, i) => `${i ? 'L' : 'M'}${x(i).toFixed(1)},${y(p.value).toFixed(1)}`).join(''));
  const area = $derived(points.length ? `${line}L${x(points.length - 1).toFixed(1)},${y(0)}L${x(0).toFixed(1)},${y(0)}Z` : '');
  const every = $derived(Math.max(1, Math.ceil(points.length / Math.max(2, Math.floor(innerW / 70)))));

  function move(e: PointerEvent) {
    const r = (e.currentTarget as SVGElement).getBoundingClientRect();
    const px = e.clientX - r.left - pad.left;
    hover = Math.max(0, Math.min(points.length - 1, Math.round((px / innerW) * (points.length - 1))));
  }
  const total = $derived(points.reduce((n, p) => n + p.value, 0));
</script>

<div class="relative" bind:clientWidth={width}>
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <svg {width} {height} role="img" aria-label="{label}: {total}{unit ? ' ' + unit : ''} in total" onpointermove={move} onpointerleave={() => (hover = null)} class="block touch-none">
    {#each ticks as t (t)}
      <line x1={pad.left} x2={width - pad.right} y1={y(t)} y2={y(t)} stroke="var(--rule)" stroke-dasharray={t ? '3 3' : ''} />
      <text x={pad.left - 8} y={y(t)} dy="0.32em" text-anchor="end" class="fill-muted text-[11px]">{t}</text>
    {/each}
    {#each points as p, i (i)}
      {#if i % every === 0}<text x={x(i)} y={height - 8} text-anchor="middle" class="fill-muted text-[11px]">{p.label}</text>{/if}
    {/each}
    <defs>
      <linearGradient id="area-fill" x1="0" x2="0" y1="0" y2="1">
        <stop offset="0%" stop-color="var(--brand)" stop-opacity="0.32" />
        <stop offset="100%" stop-color="var(--brand)" stop-opacity="0.04" />
      </linearGradient>
    </defs>
    <path d={area} fill="url(#area-fill)" />
    <path d={line} fill="none" stroke="var(--brand)" stroke-width="2" stroke-linejoin="round" stroke-linecap="round" />
    {#if hover !== null && points[hover]}
      <line x1={x(hover)} x2={x(hover)} y1={pad.top} y2={y(0)} stroke="var(--edge)" />
      <circle cx={x(hover)} cy={y(points[hover].value)} r="4.5" fill="var(--sheet)" stroke="var(--brand)" stroke-width="2" />
    {/if}
  </svg>
  {#if hover !== null && points[hover]}
    <div class="pointer-events-none absolute top-0 rounded-lg border border-rule bg-sheet px-3 py-2 text-dense shadow-float"
      style="left: {Math.min(x(hover) + 12, width - 150)}px">
      <p class="font-medium">{points[hover].label}</p>
      <p class="flex items-center gap-2 text-muted"><span class="h-2 w-2 rounded-sm bg-brand"></span>{label}<span class="ml-auto pl-3 font-mono text-ink">{points[hover].value}</span></p>
    </div>
  {/if}
</div>
