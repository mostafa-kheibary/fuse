<script>
  import { cms } from "@cms/theme";
  import Layout from "../components/Layout.svelte";
  import Seo from "../components/Seo.svelte";
  cms.response.status(404);
</script>

<Seo title="Page not found" noindex />
<Layout>
  <div class="empty-state"><h1>404</h1><p class="muted">We could not find that page.</p><a class="btn primary" href="/shop">Browse the shop</a></div>
</Layout>
