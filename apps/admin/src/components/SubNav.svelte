<script lang="ts">
  // Section tabs as real links (each view has its own URL), drawn as a segmented control.
  let { items, current, label }: { items: { href: string; label: string }[]; current: string; label: string } = $props();
</script>
<nav aria-label={label} class="-mt-2 mb-6 max-w-full overflow-x-auto">
  <ul class="inline-flex gap-1 rounded-lg bg-hover p-1">
    {#each items as it (it.href)}
      {@const on = it.href === current}
      <li><a href={'#' + it.href} aria-current={on ? 'page' : undefined}
        class="inline-flex min-h-8 items-center rounded-md px-3 text-[14px] whitespace-nowrap no-underline transition-colors {on ? 'bg-sheet font-medium text-ink shadow-card' : 'text-muted hover:text-ink'}">{it.label}</a></li>
    {/each}
  </ul>
</nav>
