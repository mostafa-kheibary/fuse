---@meta

---@class cms.SettingSpec
---@field key string
---@field label string
---@field type "text"|"number"|"boolean"|"select"|"textarea"|"secret"
---@field default? any
---@field options? string[]
---@field description? string

---@class cms.settings
local settings = {}
---@param spec cms.SettingSpec
function settings.register(spec) end
---Returns the stored value, else the registered default, else nil. Keys are namespaced `<plugin_id>.<key>`.
---@param key string
---@return any
function settings.get(key) end
---@param key string
---@param value any
function settings.set(key, value) end
