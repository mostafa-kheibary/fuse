<script>
  import Layout from "../components/Layout.svelte";
  import Listing from "../components/Listing.svelte";
  let { params = {}, query = {} } = $props();
</script>

<Layout><Listing category={params.slug} {query} base={"/category/" + params.slug} /></Layout>
