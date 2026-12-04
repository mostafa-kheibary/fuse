<script>
  import { cms } from "@cms/theme";
  import Layout from "../components/Layout.svelte";
  import Seo from "../components/Seo.svelte";
  let { params = {} } = $props();
  const page = cms.content.get("page", params.slug);
  if (!page) cms.response.status(404);
</script>

<Seo title={page ? (page.seo?.title || page.title) : "Not found"} description={page?.seo?.description || page?.excerpt || ""} />
<Layout>
  {#if page}
    <article class="narrow prose"><h1>{page.title}</h1>{@html page.body || ""}</article>
  {:else}
    <div class="empty-state"><h1>Page not found</h1><a class="btn primary" href="/">Back home</a></div>
  {/if}
</Layout>
