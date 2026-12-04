# Theme guide

A theme is a Svelte application compiled ahead of time and rendered server-side.

```
themes/storefront/
  theme.json  package.json
  src/pages/*.svelte  (Home, Shop, Product, Cart, Checkout, Order, ...)
  src/components/ src/lib/
  src/styles/app.css  assets/
```

```bash
cms theme create storefront
cms theme build storefront     # node themes-tooling/build.mjs themes/storefront
cms theme activate storefront
```

`cms theme build` writes `dist/server/*.js` (SSR), `dist/client/*.js` (hydration), `dist/assets`, `dist/fields.json`
(editable fields) and `dist/build.json`. Override the builder with `CMS_THEME_BUILD="node path/to/build.mjs"` or
`THEMES_TOOLING_DIR`.

## Data
```svelte
<script>
  import { cms } from "@cms/theme";
  const articles = cms.content.list("article", { limit: 10 });
</script>
```
Data access respects the current request's permissions. Route params arrive as the `params` prop (`/blog/:slug`).

## Editable fields
```svelte
const title = cms.field("home.hero.title", { label: "Hero title", type: "text", default: "Welcome" });
<h1>{title.value}</h1>
```
The compiler extracts every `cms.field(...)` call; the admin theme editor generates a form from them and stores
values per theme. Types: text, textarea, richtext, number, boolean, color, image, video, file, url, email,
select, multiselect, date, repeater, object, content reference.

## Tips
Keep pages SSR-safe (no `window` at module scope); put styles in `src/styles`; one layout wraps all pages.

## Plugin data
`cms.data("plugin:<id>/<route>", params)` calls the plugin's public route `GET /api/p/<id>/<route>` (null on failure).
The `storefront` theme (for the `shop` plugin) falls back to client-side fetching when server data is null.
