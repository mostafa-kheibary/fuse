<script>
  import { cms } from "@cms/theme";
  const name = cms.field("store.name", { label: "Store name", type: "text", default: "Storefront", group: "Store" }).value;
  const about = cms.field("footer.about", { label: "Footer about text", type: "textarea", default: "Thoughtfully made products, shipped fast. Questions? We are happy to help.", group: "Footer" }).value;
  const links = cms.field("footer.links", {
    label: "Footer links", type: "repeater", group: "Footer",
    default: [{ label: "Shop", url: "/shop" }, { label: "Track your order", url: "/order" }, { label: "Blog", url: "/blog" }],
    fields: { label: { type: "text", label: "Label" }, url: { type: "text", label: "URL" } },
  }).value;
  const copy = cms.field("footer.copyright", { label: "Copyright text", type: "text", default: "All rights reserved.", group: "Footer" }).value;
  const year = new Date().getFullYear();
</script>

<footer class="site-footer">
  <div class="container foot-grid">
    <div>
      <div class="brand-sm">{name}</div>
      <p class="muted">{about}</p>
    </div>
    <nav aria-label="Footer">
      {#each links as l}<a href={l.url}>{l.label}</a>{/each}
    </nav>
  </div>
  <div class="container copy">&copy; {year} {name}. {copy}</div>
</footer>
