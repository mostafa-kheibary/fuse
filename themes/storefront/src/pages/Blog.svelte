<script>
  import { cms } from "@cms/theme";
  import Layout from "../components/Layout.svelte";
  import Seo from "../components/Seo.svelte";
  const posts = cms.content.list("article", { limit: 20, sort: "-published_at" });
  const fmt = (d) => (d ? new Date(d).toISOString().slice(0, 10) : "");
</script>

<Seo title="Blog" />
<Layout>
  <div class="page-head"><h1>Blog</h1></div>
  {#if posts.length === 0}<p class="empty">No posts yet.</p>{/if}
  <div class="posts">
    {#each posts as a}
      <a class="post" href={"/blog/" + a.slug}>
        {#if a.cover_image}<img src={a.cover_image} alt="" loading="lazy" />{/if}
        <div><div class="muted small">{fmt(a.published_at)}</div><h2>{a.title}</h2><p class="muted">{a.excerpt || ""}</p></div>
      </a>
    {/each}
  </div>
</Layout>
