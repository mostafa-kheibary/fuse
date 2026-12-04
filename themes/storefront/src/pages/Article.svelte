<script>
  import { cms } from "@cms/theme";
  import Layout from "../components/Layout.svelte";
  import Seo from "../components/Seo.svelte";
  let { params = {} } = $props();
  const a = cms.content.get("article", params.slug);
  if (!a) cms.response.status(404);
</script>

<Seo title={a ? (a.seo?.title || a.title) : "Not found"} description={a?.seo?.description || a?.excerpt || ""} image={a?.cover_image || ""} type="article" />
<Layout>
  {#if a}
    <article class="narrow prose">
      <p class="muted small"><a href="/blog">&larr; Blog</a></p>
      <h1>{a.title}</h1>
      {#if a.cover_image}<img class="cover" src={a.cover_image} alt="" />{/if}
      {@html a.body || ""}
    </article>
  {:else}
    <div class="empty-state"><h1>Post not found</h1><a class="btn primary" href="/blog">All posts</a></div>
  {/if}
</Layout>
