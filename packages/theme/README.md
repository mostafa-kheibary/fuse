# @fuse-cms/theme

Runtime API used inside Fuse CMS themes. It behaves the same during server rendering and in the browser.

```svelte
<script>
  import { cms } from "@fuse-cms/theme";
  const title = cms.field("home.hero.title", { label: "Hero title", default: "Welcome" });
  const articles = cms.content.list("article", { limit: 10 });
</script>
```

You normally do not install this directly: `@fuse-cms/theme-tooling` depends on it and resolves the import
when it builds a theme. See the [theme guide](https://github.com/mostafa-kheibary/fuse/blob/main/docs/themes.md).
