<script>
  import { cms } from "@cms/theme";
  import Header from "./Header.svelte";
  import Footer from "./Footer.svelte";
  let { children } = $props();
  const accent = cms.field("store.accent", { label: "Accent color", type: "color", default: "#4f46e5", group: "Store" }).value;
  const accentOk = /^#[0-9a-fA-F]{3,8}$|^(rgb|hsl)a?\([0-9 ,.%]+\)$/.test(accent || "") ? accent : "#4f46e5";
</script>

<div class="shell" style="--accent: {accentOk}">
  <Header />
  <main class="container main">{@render children()}</main>
  <Footer />
</div>
