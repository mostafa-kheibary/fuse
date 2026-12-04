<script>
  // Thin Svelte wrapper: the UI itself lives in the dependency-free ES module assets/admin/Categories.js,
  // which is what the admin loads at runtime (no build step needed).
  import { onMount } from 'svelte';
  import { mount } from '../../assets/admin/Categories.js';
  let { api, notify, ...rest } = $props();
  let el;
  onMount(() => {
    const handle = mount(el, { api, notify, ...rest });
    return () => handle.destroy();
  });
</script>

<div bind:this={el}></div>
