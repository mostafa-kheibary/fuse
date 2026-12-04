<script>
  import { cms } from "@cms/theme";
  import Layout from "../components/Layout.svelte";
  import Seo from "../components/Seo.svelte";
  import ProductGrid from "../components/ProductGrid.svelte";
  import { remote } from "../lib/remote.svelte.js";
  import { normList, categoryName, categorySlug } from "../lib/shop.js";

  const hero = {
    eyebrow: cms.field("home.hero.eyebrow", { label: "Hero eyebrow", type: "text", default: "New season", group: "Home hero" }).value,
    title: cms.field("home.hero.title", { label: "Hero title", type: "text", default: "Everything you need, beautifully made", group: "Home hero" }).value,
    subtitle: cms.field("home.hero.subtitle", { label: "Hero subtitle", type: "textarea", default: "Discover our curated collection of products designed to last.", group: "Home hero" }).value,
    image: cms.field("home.hero.image", { label: "Hero image", type: "image", default: "", group: "Home hero" }).value,
    cta: cms.field("home.hero.cta_label", { label: "Button label", type: "text", default: "Shop now", group: "Home hero" }).value,
    link: cms.field("home.hero.cta_link", { label: "Button link", type: "text", default: "/shop", group: "Home hero" }).value,
    bg: cms.field("home.hero.background", { label: "Hero background color", type: "color", default: "#eef2ff", group: "Home hero" }).value,
  };
  const featTitle = cms.field("home.featured.title", { label: "Featured section title", type: "text", default: "Featured products", group: "Home sections" }).value;
  const catTitle = cms.field("home.categories.title", { label: "Categories section title", type: "text", default: "Shop by category", group: "Home sections" }).value;
  const props_ = cms.field("home.value_props", {
    label: "Value props", type: "repeater", group: "Home sections",
    default: [
      { icon: "🚚", title: "Free shipping", text: "On all orders over $50" },
      { icon: "↩️", title: "Easy returns", text: "30 days, no questions asked" },
      { icon: "🔒", title: "Secure checkout", text: "Your details stay private" },
    ],
    fields: { icon: { type: "text", label: "Icon / emoji" }, title: { type: "text", label: "Title" }, text: { type: "text", label: "Text" } },
  }).value;

  const featured = remote("shop.products", { featured: true, limit: 8 });
  const cats = remote("shop.categories", {});
  const items = $derived(normList(featured.data).items);
  const catList = $derived(Array.isArray(cats.data) ? cats.data : cats.data?.items || []);
</script>

<Seo />
<Layout>
  <section class="hero" style="background: {/^#[0-9a-fA-F]{3,8}$/.test(hero.bg) ? hero.bg : '#eef2ff'}">
    <div class="hero-text">
      {#if hero.eyebrow}<div class="eyebrow">{hero.eyebrow}</div>{/if}
      <h1>{hero.title}</h1>
      <p>{hero.subtitle}</p>
      {#if hero.cta}<a class="btn primary lg" href={hero.link}>{hero.cta}</a>{/if}
    </div>
    {#if hero.image}<div class="hero-img"><img src={hero.image} alt="" /></div>{/if}
  </section>

  {#if props_.length}
    <section class="values">
      {#each props_ as v}
        <div class="value"><div class="vi">{v.icon}</div><div><strong>{v.title}</strong><div class="muted">{v.text}</div></div></div>
      {/each}
    </section>
  {/if}

  <section class="section">
    <div class="section-head"><h2>{featTitle}</h2><a href="/shop">View all &rarr;</a></div>
    <ProductGrid {items} loading={featured.loading} empty="Products will appear here soon." />
  </section>

  {#if catList.length}
    <section class="section">
      <div class="section-head"><h2>{catTitle}</h2></div>
      <div class="tiles">
        {#each catList as c}
          <a class="tile" href={"/category/" + categorySlug(c)} style={c.image ? `background-image:linear-gradient(rgba(0,0,0,.35),rgba(0,0,0,.35)),url('${encodeURI(c.image)}')` : ""}>
            <span>{categoryName(c)}</span>
          </a>
        {/each}
      </div>
    </section>
  {/if}
</Layout>
