<script lang="ts">
  import ContentList from './ContentList.svelte';
  import Terms from './Terms.svelte';
  import SubNav from '../components/SubNav.svelte';
  // The blog is the `article` content type plus the categories and tags that file it.
  let { view = '' }: { view?: string } = $props();
  const items = [{ href: '/blog', label: 'Articles' }, { href: '/blog/categories', label: 'Categories' }, { href: '/blog/tags', label: 'Tags' }];
</script>
{#snippet nav()}<SubNav label="Blog sections" {items} current={'/blog' + (view ? '/' + view : '')} />{/snippet}
{#if view === 'categories' || view === 'tags'}
  <Terms kind={view} {nav} />
{:else}
  <ContentList type="article" title="Blog" description="Articles, and the categories and tags readers browse them by." {nav} />
{/if}
