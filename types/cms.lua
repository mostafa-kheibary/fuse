---@meta
-- Fuse CMS Lua API definitions for lua-language-server (LuaLS). Do not `require` this file.

---@class cms
---@field routes cms.routes       Register HTTP routes (needs `routes.register`)
---@field db cms.db               Entity data access (needs `database.read` / `database.write`)
---@field entities cms.entities   Entity registration
---@field events cms.events       Event bus (`events.subscribe` / `events.emit`)
---@field jobs cms.jobs           Background and scheduled jobs (`jobs.register`)
---@field admin cms.admin         Admin navigation, pages, widgets (`admin.register`)
---@field ui cms.ui               Svelte component registry
---@field settings cms.settings   Plugin settings
---@field permissions cms.permissions Permission registry
---@field content_types cms.content_types Custom content types (`content.register`)
---@field roles cms.roles         Grant plugin permissions to roles
---@field http cms.http           Outbound HTTP (needs `http.outbound`)
---@field log cms.log             Structured logging
---@field json cms.json           JSON helpers
---@field plugin_id string        Id of the running plugin
---@field version string          Plugin runtime version
cms = {}

---Lifecycle table. Define any of these functions in main.lua.
---@class cms.Plugin
---@field install? fun()
---@field activate? fun()
---@field deactivate? fun()
---@field uninstall? fun()
---@field upgrade? fun(previous_version: string)
---@type cms.Plugin
plugin = {}
