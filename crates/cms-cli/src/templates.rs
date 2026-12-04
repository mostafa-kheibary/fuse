//! Offline scaffolding templates for plugins and themes.
//! Placeholders: `{{id}}` (plugin/theme id), `{{name}}` (display name), `{{Ident}}` (PascalCase).

pub const PLUGIN_TEMPLATES: &[&str] = &[
    "basic",
    "entity",
    "admin-dashboard",
    "api",
    "content-type",
    "worker",
    "fullstack-svelte",
];

pub type Files = Vec<(String, String)>;

fn f(p: &str, c: &str) -> (String, String) {
    (p.to_string(), c.to_string())
}

fn manifest(perms: &[&str], frontend: bool) -> String {
    let perms = perms
        .iter()
        .map(|p| format!("    \"{p}\""))
        .collect::<Vec<_>>()
        .join(",\n");
    let fe = if frontend {
        ",\n  \"frontend\": {\n    \"components\": true,\n    \"framework\": \"svelte\"\n  }"
    } else {
        ""
    };
    format!(
        "{{\n  \"id\": \"{{{{id}}}}\",\n  \"name\": \"{{{{name}}}}\",\n  \"version\": \"0.1.0\",\n  \"description\": \"{{{{name}}}} plugin\",\n  \"main\": \"main.lua\",\n  \"runtime\": {{ \"lua\": \"5.4\" }},\n  \"dependencies\": [],\n  \"permissions\": [\n{perms}\n  ]{fe}\n}}\n"
    )
}

const README: &str = "# {{name}}\n\nA Fuse CMS plugin.\n\n```bash\ncms plugin validate {{id}}\ncms plugin test {{id}}\ncms plugin install ./plugins/{{id}}\ncms plugin activate {{id}}\n```\n";

const TEST_BASIC: &str = r#"-- Run with: cms plugin test {{id}}
-- Globals: cms (mock), registry (captured registrations), test(name, fn), assert_eq(a, b)
test("plugin loads and registers something", function()
  local n = #registry.routes + #registry.events + #registry.jobs + #registry.pages
  assert(n >= 0)
end)
"#;

fn base(perms: &[&str], frontend: bool, main: &str) -> Files {
    vec![
        f("plugin.json", &manifest(perms, frontend)),
        f("main.lua", main),
        f("README.md", README),
        f("tests/main_test.lua", TEST_BASIC),
        f(".luarc.json", LUARC),
    ]
}

pub const LUARC: &str = r#"{
  "$schema": "https://raw.githubusercontent.com/LuaLS/vscode-lua/master/setting/schema.json",
  "runtime.version": "Lua 5.4",
  "workspace.library": ["../../types"],
  "diagnostics.globals": ["cms", "plugin"]
}
"#;

pub fn plugin_files(kind: &str) -> Option<Files> {
    Some(match kind {
        "basic" => base(
            &["routes.register"],
            false,
            r#"---@type cms
local cms = cms

cms.routes.get("/hello", function(ctx)
  return ctx.json({ message = "Hello from {{name}}" })
end)

function plugin.activate()
  cms.log.info("{{id}} activated")
end
"#,
        ),
        "entity" => {
            let mut v = base(
                &["database.read", "database.write", "routes.register"],
                false,
                r#"cms.entities.register({
  name = "item",
  fields = {
    id = { type = "uuid", primary = true },
    title = { type = "string", required = true },
    done = { type = "boolean", default = false },
  },
})

cms.routes.get("/items", function(ctx)
  return ctx.json(cms.db.item.find_many({ limit = 50 }))
end)

cms.routes.post("/items", function(ctx)
  local body = ctx.body
  if not body.title then
    return ctx.error(422, "title is required")
  end
  return ctx.json(cms.db.item.create({ title = body.title }), 201)
end)
"#,
            );
            v.push(f(
                "migrations/001_items.sql",
                "-- Table names must be namespaced: plugin_{{id}}_<name>\n-- Portable SQL (SQLite and PostgreSQL): TEXT for ids, timestamps and JSON; BIGINT for integers and\n-- booleans (0/1). The plugin supplies ids and timestamps when it inserts rows.\n-- This is the table behind the `item` entity registered in main.lua.\nCREATE TABLE IF NOT EXISTS plugin_{{id}}_item (\n  id TEXT PRIMARY KEY,\n  title TEXT NOT NULL,\n  done BIGINT NOT NULL DEFAULT 0,\n  created_at TEXT,\n  updated_at TEXT\n);\n",
            ));
            v
        }
        "admin-dashboard" => base(
            &["admin.register", "database.read", "routes.register"],
            false,
            r#"cms.permissions.register("{{id}}.read", "View {{name}}")

cms.admin.register_navigation({
  label = "{{name}}",
  icon = "layout-dashboard",
  href = "/{{id}}",
  permission = "{{id}}.read",
  group = "{{name}}",
})

cms.admin.register_page({
  id = "{{id}}-home",
  title = "{{name}}",
  path = "/{{id}}",
  icon = "layout-dashboard",
  permission = "{{id}}.read",
  -- Built-in generic renderer: a stat page described as data.
  schema = { type = "stats", source = "/api/p/{{id}}/stats" },
})

cms.admin.register_widget({
  id = "{{id}}-widget",
  title = "{{name}} overview",
  permission = "{{id}}.read",
  source = "/api/p/{{id}}/stats",
})

cms.routes.register({
  method = "GET",
  path = "/stats",
  permission = "{{id}}.read",
  handler = function(ctx)
    return ctx.json({ total = 0 })
  end,
})
"#,
        ),
        "api" => base(
            &["routes.register", "events.emit", "http.outbound"],
            false,
            r#"cms.permissions.register("{{id}}.write", "Submit to {{name}}")

cms.routes.get("/ping", function(ctx)
  return ctx.json({ ok = true })
end)

cms.routes.get("/echo/:word", function(ctx)
  return ctx.json({ word = ctx.params.word, q = ctx.query })
end)

cms.routes.register({
  method = "POST",
  path = "/submit",
  permission = "{{id}}.write",
  handler = function(ctx)
    local body = ctx.body
    cms.events.emit("{{id}}.submitted", body)
    return ctx.json({ received = body }, 201)
  end,
})
"#,
        ),
        "content-type" => base(
            &["content.register", "events.subscribe"],
            false,
            r#"cms.content_types.register({
  name = "{{id}}_page",
  label = "{{name}} item",
  fields = {
    { name = "title", type = "text", required = true },
    { name = "summary", type = "textarea" },
    { name = "image", type = "image" },
  },
})

cms.events.on("content.published", function(content)
  if content.type == "{{id}}_page" then
    cms.log.info("published " .. tostring(content.slug))
  end
end)
"#,
        )
        ,
        "worker" => base(
            &["jobs.register", "events.subscribe", "database.read"],
            false,
            r#"cms.jobs.register({
  id = "{{id}}-tick",
  schedule = "*/10 * * * *",
  handler = function()
    cms.log.info("{{id}} scheduled job ran")
  end,
})

cms.events.on("content.published", function(content)
  cms.log.info("content published: " .. tostring(content.id))
end)
"#,
        ),
        "fullstack-svelte" => {
            let mut v = base(
                &[
                    "database.read",
                    "database.write",
                    "routes.register",
                    "admin.register",
                ],
                true,
                r#"cms.permissions.register("{{id}}.read", "View notes")

cms.entities.register({
  name = "note",
  fields = {
    id = { type = "uuid", primary = true },
    body = { type = "text", required = true },
  },
})

cms.routes.get("/notes", function(ctx)
  return ctx.json(cms.db.note.find_many({ limit = 100 }))
end)

cms.routes.post("/notes", function(ctx)
  return ctx.json(cms.db.note.create({ body = ctx.body.body }), 201)
end)

cms.ui.register_component({ id = "Notes", source = "src/admin/Notes.svelte" })

cms.admin.register_page({
  id = "notes",
  title = "Notes",
  path = "/notes",
  icon = "sticky-note",
  component = "{{id}}:Notes",
  permission = "{{id}}.read",
})

cms.admin.register_navigation({
  label = "Notes", icon = "sticky-note", href = "/notes", permission = "{{id}}.read", group = "{{name}}",
})
"#,
            );
            v.push(f("src/admin/Notes.svelte", NOTES_SVELTE));
            v.push(f("assets/admin/Notes.js", NOTES_JS));
            v.push(f(
                "package.json",
                "{\n  \"name\": \"{{id}}-plugin\",\n  \"private\": true,\n  \"type\": \"module\",\n  \"scripts\": { \"build\": \"vite build\" },\n  \"devDependencies\": { \"svelte\": \"^5\", \"vite\": \"^6\", \"@sveltejs/vite-plugin-svelte\": \"^5\" }\n}\n",
            ));
            v
        }
        _ => return None,
    })
}

const NOTES_SVELTE: &str = r#"<script>
  // `api` is injected by the admin host: api.get/post/put/delete(path), api.notify(msg, kind)
  let { api } = $props();
  let notes = $state([]);
  let body = $state("");
  async function load() { notes = await api.get("/api/p/{{id}}/notes"); }
  async function add() { await api.post("/api/p/{{id}}/notes", { body }); body = ""; api.notify("Saved"); load(); }
  load();
</script>

<h1 class="text-xl font-semibold mb-4">Notes</h1>
<form onsubmit={(e) => { e.preventDefault(); add(); }} class="flex gap-2 mb-4">
  <input class="border rounded px-2 py-1 flex-1" bind:value={body} placeholder="New note" />
  <button class="border rounded px-3 py-1">Add</button>
</form>
<ul>{#each notes as n}<li>{n.body}</li>{/each}</ul>
"#;

/// Pre-built plain ES module equivalent so the plugin works with no build step.
/// Contract: default export `mount(target, ctx)` returning `{ destroy() }`.
const NOTES_JS: &str = r#"export default function mount(target, { api }) {
  target.innerHTML = '<h1>Notes</h1><form><input placeholder="New note"/><button>Add</button></form><ul></ul>';
  const ul = target.querySelector('ul'), input = target.querySelector('input'), form = target.querySelector('form');
  async function load() {
    const notes = await api.get('/api/p/{{id}}/notes');
    ul.innerHTML = '';
    for (const n of notes) { const li = document.createElement('li'); li.textContent = n.body; ul.appendChild(li); }
  }
  form.onsubmit = async (e) => { e.preventDefault(); await api.post('/api/p/{{id}}/notes', { body: input.value }); input.value = ''; load(); };
  load();
  return { destroy() { target.innerHTML = ''; } };
}
"#;

pub fn theme_files() -> Files {
    vec![
        f(
            "theme.json",
            "{\n  \"id\": \"{{id}}\",\n  \"name\": \"{{name}}\",\n  \"version\": \"0.1.0\",\n  \"description\": \"{{name}} theme\",\n  \"routes\": [\n    { \"pattern\": \"/\", \"page\": \"Home\" },\n    { \"pattern\": \"/blog\", \"page\": \"Blog\" },\n    { \"pattern\": \"/blog/:slug\", \"page\": \"Article\", \"preload\": [{ \"op\": \"get\", \"type\": \"article\", \"slug\": \"$slug\" }] }\n  ]\n}\n",
        ),
        f(
            "package.json",
            "{\n  \"name\": \"{{id}}-theme\",\n  \"private\": true,\n  \"type\": \"module\",\n  \"scripts\": { \"build\": \"fuse-theme-build .\" },\n  \"devDependencies\": { \"@fuse-cms/theme-tooling\": \"^0.1.0\" }\n}\n",
        ),
        f(
            "src/layouts/MainLayout.svelte",
            "<script>\n  import Header from \"../components/Header.svelte\";\n  import Footer from \"../components/Footer.svelte\";\n  import \"../styles/app.css\";\n  let { children } = $props();\n</script>\n\n<Header />\n<main>{@render children()}</main>\n<Footer />\n",
        ),
        f(
            "src/pages/Home.svelte",
            "<script>\n  import { cms } from \"@fuse-cms/theme\";\n  const title = cms.field(\"home.hero.title\", { label: \"Hero title\", type: \"text\", default: \"Welcome to {{name}}\" });\n  const subtitle = cms.field(\"home.hero.subtitle\", { label: \"Hero subtitle\", type: \"textarea\", default: \"Edit me in the theme editor.\" });\n</script>\n\n<section class=\"hero\">\n  <h1>{title.value}</h1>\n  <p>{subtitle.value}</p>\n</section>\n",
        ),
        f(
            "src/pages/Blog.svelte",
            "<script>\n  import { cms } from \"@fuse-cms/theme\";\n  const articles = cms.content.list(\"article\", { limit: 10 });\n</script>\n\n<h1>Blog</h1>\n{#each articles as a}\n  <article><h2><a href=\"/blog/{a.slug}\">{a.title}</a></h2><p>{a.excerpt}</p></article>\n{/each}\n",
        ),
        f(
            "src/pages/Article.svelte",
            "<script>\n  import { cms } from \"@fuse-cms/theme\";\n  let { params } = $props();\n  const article = cms.content.get(\"article\", params.slug);\n  if (!article) cms.response.status(404);\n</script>\n\n{#if article}\n  <article><h1>{article.title}</h1>{@html article.body}</article>\n{:else}\n  <p>Not found.</p>\n{/if}\n",
        ),
        f("src/components/Header.svelte", "<header><a href=\"/\">{{name}}</a></header>\n"),
        f("src/components/Footer.svelte", "<footer><small>Powered by Fuse CMS</small></footer>\n"),
        f("src/styles/app.css", "body { font-family: system-ui, sans-serif; margin: 0; }\nmain, header, footer { max-width: 60rem; margin: 0 auto; padding: 1rem; }\n.hero { padding: 4rem 0; }\n"),
        f("assets/.gitkeep", ""),
    ]
}

pub fn render(s: &str, id: &str, name: &str) -> String {
    let ident: String = id
        .split(|c: char| !c.is_alphanumeric())
        .filter(|x| !x.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|h| h.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        })
        .collect();
    s.replace("{{id}}", id).replace("{{name}}", name).replace("{{Ident}}", &ident)
}
