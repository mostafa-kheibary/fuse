<script>
  import { cms } from "@fuse-cms/theme";
  const title = cms.field("home.hero.title", { label: "Hero title", type: "text", default: "Default title" });
</script>

<h1>{title.value}</h1>
