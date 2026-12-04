<script>
  // Shared by /shop and /category/:slug: filters, search, sort, pagination.
  import { cms } from "@cms/theme";
  import { remote } from "../lib/remote.svelte.js";
  import { normList, categorySlug, categoryName, qs } from "../lib/shop.js";
  import ProductGrid from "./ProductGrid.svelte";
  import Pagination from "./Pagination.svelte";
  import Seo from "./Seo.svelte";

  let { category = "", query = {}, base = "/shop" } = $props();
  const PER = 12;
  const page = Math.max(1, parseInt(query.page || "1", 10) || 1);
  const q = query.q || "";
  const sort = query.sort || "";
  const params = { limit: PER, offset: (page - 1) * PER };
  if (category) params.category = category;
  if (q) params.q = q;
  if (sort) params.sort = sort;

  const products = remote("shop.products", params);
  const cats = remote("shop.categories", {});
  const list = $derived(normList(products.data));
  const catList = $derived(Array.isArray(cats.data) ? cats.data : cats.data?.items || []);
  const current = $derived(catList.find((c) => categorySlug(c) === category));
  const heading = $derived(category ? categoryName(current) || category : q ? `Results for "${q}"` : "All products");
  const pages = $derived(Math.max(1, Math.ceil(list.total / PER)));
  const keep = { q: q || undefined, sort: sort || undefined };
</script>

<Seo title={heading} description={current?.description || ""} noindex={!!q} />

<div class="page-head">
  <h1>{heading}</h1>
  {#if !products.loading}<p class="muted">{list.total} {list.total === 1 ? "product" : "products"}</p>{/if}
</div>

<div class="toolbar">
  <div class="chips">
    <a class="chip" class:active={!category} href="/shop">All</a>
    {#each catList as c}
      <a class="chip" class:active={categorySlug(c) === category} href={"/category/" + categorySlug(c)}>{categoryName(c)}</a>
    {/each}
  </div>
  <form method="get" action={base} class="filters">
    <input type="search" name="q" value={q} placeholder="Search…" aria-label="Search" />
    <select name="sort" aria-label="Sort" onchange={(e) => e.currentTarget.form.submit()}>
      <option value="" selected={!sort}>Newest</option>
      <option value="price_asc" selected={sort === "price_asc"}>Price: low to high</option>
      <option value="price_desc" selected={sort === "price_desc"}>Price: high to low</option>
      <option value="title" selected={sort === "title"}>Name</option>
    </select>
    <button class="btn small" type="submit">Apply</button>
  </form>
</div>

<ProductGrid items={list.items} loading={products.loading} empty={products.error ? "Could not load products." : "No products match your search."} />
<Pagination {base} query={keep} {page} {pages} />
