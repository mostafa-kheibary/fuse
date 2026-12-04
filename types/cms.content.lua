---@meta

---@class cms.ContentFieldSpec
---@field name string
---@field type "text"|"textarea"|"richtext"|"number"|"boolean"|"date"|"image"|"select"|"reference"|"json"
---@field required? boolean
---@field options? string[]

---@class cms.ContentTypeSpec
---@field name string
---@field label? string
---@field fields cms.ContentFieldSpec[]

---@class cms.ContentItem
---@field id string
---@field type string
---@field slug string
---@field title string
---@field status "draft"|"published"|"archived"
---@field data table<string,any>

---Needs `content.register`.
---@class cms.content_types
local content_types = {}
---@param spec cms.ContentTypeSpec
function content_types.register(spec) end
