---@meta

---@class cms.AdminPage
---@field id string
---@field title string
---@field path string                 Admin-relative path, e.g. "/products"
---@field icon? string                Lucide icon name
---@field component? string           "<plugin_id>:<ComponentId>" registered with cms.ui.register_component
---@field schema? table               Alternative to component: declarative page definition
---@field permission? string

---@class cms.AdminNav
---@field label string
---@field href string
---@field icon? string
---@field permission? string
---@field group? string
---@field order? integer

---@class cms.AdminWidget
---@field id string
---@field title string
---@field component? string
---@field source? string              API path providing widget data
---@field permission? string
---@field size? "sm"|"md"|"lg"

---Needs `admin.register`.
---@class cms.admin
local admin = {}
---@param spec cms.AdminPage
function admin.register_page(spec) end
---@param spec cms.AdminNav
function admin.register_navigation(spec) end
---@param spec cms.AdminWidget
function admin.register_widget(spec) end

---@class cms.ComponentSpec
---@field id string
---@field source string   Path to .svelte source relative to plugin root
---@field target? "admin"|"theme"  default "admin"

---Components are compiled at install/build time to assets/admin/<id>.js (ES module, `export default function mount(target, ctx)`).
---@class cms.ui
local ui = {}
---@param spec cms.ComponentSpec
function ui.register_component(spec) end
