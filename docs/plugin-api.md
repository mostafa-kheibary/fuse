# Plugin API reference

Annotated signatures live in `types/*.lua` (LuaLS). A plugin is a directory:

```
plugin.json  main.lua  migrations/  src/admin/*.svelte  assets/admin/*.js  tests/  README.md
```

## Manifest (`plugin.json`)
| Field | Rules |
|---|---|
| `id` | `^[a-z][a-z0-9_]{0,31}$`, unique; tables are `plugin_<id>_*`, routes `/api/p/<id>/*` |
| `name`, `version` | version is semver `x.y.z` |
| `main` | relative `.lua` file (default `main.lua`) |
| `runtime.lua` | `"5.4"` |
| `dependencies` | array of plugin ids |
| `permissions` | capabilities, enforced at call time (below) |
| `frontend` | `{ "components": true, "framework": "svelte" }` |

Capabilities: `database.read database.write routes.register content.register admin.register events.subscribe
events.emit jobs.register media.read http.outbound roles.grant`.

## Lifecycle
Define on the global `plugin` table: `install()`, `activate()`, `deactivate()`, `uninstall()`, `upgrade(previous_version)`.
Deactivation never deletes data.

## Sandbox
Removed: `os`, `io`, `debug`, `package`, `load*`, `dofile`. `require("mod")` loads `mod.lua` inside the plugin.
Instruction, time and memory limits apply to handlers and jobs. There is no wall clock; use jobs for periodic work.

## API
- **Routes** (`routes.register`): `cms.routes.get|post|put|patch|delete(path, [opts], handler)` or
  `cms.routes.register{method, path, permission, auth, handler}`. `opts`: `permission` (user needs it), `auth` (login required).
  Without either the route is public. Paths support `:param`. Handler gets `ctx`:
  `ctx.params ctx.query ctx.body ctx.headers ctx.user` and returns `ctx.json(data, status)`, `ctx.error(status, msg)`,
  `ctx.text`, `ctx.html`, `ctx.status(code)`, `ctx.redirect(url)`.
- **Entities** (`database.write` to register): `cms.entities.register{name, fields}`; field types `uuid string text integer
  bigint decimal float boolean json datetime date`, with `primary required unique default`. `id`, `created_at`,
  `updated_at` are added automatically. Use SQL migrations for complex schemas; tables must be `plugin_<id>_<name>`.
- **DB** (`database.read/write`): `cms.db.<entity>.create(data) find_by_id(id) find_one(opts) find_many(opts) count(opts)
  update(id, data) delete(id)`. `opts`: `where` (equality or `{gt=,lt=,gte=,lte=,ne=,like=,ilike=,is_null=}`), `order_by`, `limit`, `offset`.
  All queries are parameterized.
- **Events**: `cms.events.on(name, fn)` (`events.subscribe`), `cms.events.emit(name, payload)` (`events.emit`).
  Core events: `user.registered user.login content.created content.updated content.published media.uploaded
  plugin.activated theme.activated`. Custom event names must be dotted and not use a reserved prefix.
- **Jobs** (`jobs.register`): `cms.jobs.register{id, schedule = "*/10 * * * *", handler}`; 5-field cron, UTC.
- **Admin** (`admin.register`): `cms.admin.register_navigation{label, href, icon, group, permission}`,
  `register_page{id, title, path, icon, component = "<plugin>:<Name>", permission}`, `register_widget{...}`,
  `cms.ui.register_component{id, source}`.
- **Settings**: `cms.settings.register{key, label, type, default, options}`, `cms.settings.get(key)`, `cms.settings.set(key, v)`.
- **Permissions**: `cms.permissions.register(name, description)`, `cms.roles.grant(role, names)`.
- **Content types** (`content.register`): `cms.content_types.register{name, label, fields}`.
- **HTTP** (`http.outbound`): `cms.http.get|delete(url, opts)`, `post|put|patch(url, body, opts)`, `request{...}`; private IPs are blocked.
- **Misc**: `cms.log.debug|info|warn|error(msg)`, `cms.json.encode|decode|array`, `cms.plugin_id`.

## Frontend components
Svelte sources in `src/admin/` are compiled at install/build time. Each component is also shipped as a plain ES module
`assets/admin/<Name>.js` with `export default function mount(target, { api }) -> { destroy() }`, so plugins work
without a build step. `api` is the host-provided client: `get/post/put/delete(path, body)` (cookies and permissions
applied by the server) and `notify(message, kind)`. Components never receive DB handles.
The page `component = "shop:Products"` resolves to plugin `shop`, component `Products`.

## Migrations
`migrations/NNN_name.sql`, applied in order, tracked in `plugin_migrations`. `cms plugin validate` rejects
tables not named `plugin_<id>_*`.

## Testing
See [getting-started](getting-started.md#plugin-tests). Reference: `plugins/shop/tests`.
