---@meta

---@alias cms.Row table<string,any>

---@class cms.FindOptions
---@field where? table<string,any>   Equality filters, or per-field operator tables: { price = { gt = 10, lte = 100 } }. Operators: eq ne gt gte lt lte like ilike is_null
---@field order_by? string           e.g. "created_at desc"
---@field limit? integer
---@field offset? integer

---Data access for one registered entity. Access as `cms.db.<entity_name>`.
---All queries are parameterized; field names are validated against the entity schema.
---@class cms.EntityStore
local Store = {}
---@param data cms.Row
---@return cms.Row
function Store.create(data) end
---@param id string
---@return cms.Row|nil
function Store.find_by_id(id) end
---@param opts? cms.FindOptions
---@return cms.Row|nil
function Store.find_one(opts) end
---@param opts? cms.FindOptions
---@return cms.Row[]
function Store.find_many(opts) end
---@param opts? cms.FindOptions
---@return integer
function Store.count(opts) end
---@param id string
---@param data cms.Row
---@return cms.Row|nil
function Store.update(id, data) end
---@param id string
---@return boolean deleted
function Store.delete(id) end

---@class cms.db
---@field [string] cms.EntityStore
