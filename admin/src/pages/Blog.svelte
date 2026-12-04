<script lang="ts">
  import PageHeader from '../components/PageHeader.svelte';
  import ContentList from './ContentList.svelte';
  import Taxonomy from './Taxonomy.svelte';
  let tab = $state<'articles' | 'categories' | 'tags'>('articles');
</script>
<PageHeader title="Blog" sub="Articles, categories and tags" />
<div class="mb-4 flex gap-1 border-b">
  {#each ['articles', 'categories', 'tags'] as t}
    <button class="-mb-px border-b-2 px-3 py-1.5 text-sm capitalize {tab === t ? 'border-indigo-600 font-semibold' : 'border-transparent text-slate-500'}" onclick={() => (tab = t as typeof tab)}>{t}</button>
  {/each}
</div>
{#if tab === 'articles'}<ContentList type="article" />{:else}<Taxonomy kind={tab} />{/if}
