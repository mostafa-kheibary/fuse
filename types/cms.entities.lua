---@meta

---@alias cms.FieldType "uuid"|"string"|"text"|"integer"|"decimal"|"boolean"|"datetime"|"date"|"json"

---@class cms.FieldSpec
---@field type cms.FieldType
---@field primary? boolean
---@field required? boolean
---@field unique? boolean
---@field default? any
---@field index? boolean
---@field references? string  Another entity name

---@class cms.EntitySpec
---@field name string                         Accessed as cms.db.<name>
---@field table? string                       Defaults to plugin_<plugin_id>_<name>s
---@field fields table<string,cms.FieldSpec>

---Entity registration is validated against the plugin's SQL migrations; it never alters production schemas silently.
---@class cms.entities
local entities = {}
---@param spec cms.EntitySpec
function entities.register(spec) end
