# @fuse-cms/theme-tooling

Compiles a Fuse CMS theme (Svelte 5) and renders it on the server.

| File | Role |
|---|---|
| `build.mjs` | `fuse-theme-build <theme-dir>`: writes `dist/server`, `dist/client`, `dist/assets`, `dist/fields.json`, `dist/build.json` |
| `ssr-worker.mjs` | long-lived Node process the Fuse server talks to (newline-delimited JSON on stdio) to render pages |

```bash
npx @fuse-cms/theme-tooling themes/mytheme      # or: cms theme build mytheme
```

Programmatic use: `import { buildTheme } from "@fuse-cms/theme-tooling"`.
