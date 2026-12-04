<script>
  import { cms } from "@cms/theme";
  let { title = "", description = "", image = "", type = "website", jsonld = null, noindex = false } = $props();
  const storeName = cms.field("store.name", { label: "Store name", type: "text", default: "Storefront", group: "Store" }).value;
  const defaultDesc = cms.field("store.description", { label: "Default meta description", type: "textarea", default: "Quality products, fast shipping.", group: "Store" }).value;
  const full = $derived(title ? `${title} | ${storeName}` : storeName);
  const desc = $derived(description || defaultDesc);
  const ld = $derived(jsonld ? `<script type="application/ld+json">${JSON.stringify(jsonld).replace(/</g, "\\u003c")}<\/script>` : "");
</script>

<svelte:head>
  <title>{full}</title>
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <meta name="description" content={desc} />
  {#if noindex}<meta name="robots" content="noindex" />{/if}
  <meta property="og:site_name" content={storeName} />
  <meta property="og:title" content={title || storeName} />
  <meta property="og:description" content={desc} />
  <meta property="og:type" content={type} />
  {#if image}<meta property="og:image" content={image} /><meta name="twitter:card" content="summary_large_image" />{/if}
  {#if ld}{@html ld}{/if}
</svelte:head>
