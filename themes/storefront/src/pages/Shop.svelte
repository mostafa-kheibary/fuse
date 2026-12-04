<script>
  import Layout from "../components/Layout.svelte";
  import Listing from "../components/Listing.svelte";
  let { query = {} } = $props();
</script>

<Layout><Listing {query} base="/shop" /></Layout>
