# Theme guide

A theme is a Svelte application compiled ahead of time and rendered server-side.

```
themes/<name>/
  theme.json  package.json
  src/pages/*.svelte  (Home, Page, Article, NotFound, ...)
  src/components/ src/lib/
  src/styles/app.css  assets/
```

```bash
cms theme create mytheme
cms theme build mytheme        # runs fuse-theme-build from @fuse-cms/theme-tooling
cms theme install themes/mytheme --activate   # upload to the running server, which builds it
```

The server installs themes from uploads only: Themes → Upload theme in the admin, or `cms theme install`. Upload
a `.zip` or `.tar.gz` with `theme.json` at the root or inside one top-level folder (RAR is not supported). The
server stores it in `DATA_DIR/themes/<id>` and builds it unless the archive already contains `dist/build.json`.
If that build fails the theme is still installed, unbuilt, and the response carries the build output; an upload
that would replace the active theme with a version that does not build is refused instead. Uploading an
installed id replaces its files and keeps its theme settings. `DELETE /api/v1/themes/<id>` removes an inactive
theme with its settings.

`cms theme build` writes `dist/server/*.js` (SSR), `dist/client/*.js` (hydration), `dist/assets`, `dist/fields.json`
(editable fields) and `dist/build.json`. Override the builder with `CMS_THEME_BUILD="node path/to/build.mjs"` or
`THEMES_TOOLING_DIR`.

## Data
```svelte
<script>
  import { cms } from "@fuse-cms/theme";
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
Themes can fall back to client-side fetching when server data is null.
