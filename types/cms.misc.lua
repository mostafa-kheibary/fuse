---@meta

---@class cms.permissions
local permissions = {}
---Register a permission such as "products.read" so admins can grant it to roles.
---@param name string
---@param description? string
function permissions.register(name, description) end
---@class cms.roles
local roles = {}
---Grant permissions to a role on activation. Without the `roles.grant` capability a plugin may only grant permissions it registered itself.
---@param role string
---@param names string|string[]
function roles.grant(role, names) end

---Needs `http.outbound`.
---@class cms.http
local http = {}
---@class cms.HttpResponse
---@field status integer
---@field ok boolean
---@field json any|nil   Parsed body when it is valid JSON
---@field body string
---@field headers table<string,string>
---@param url string
---@param opts? { headers?: table<string,string>, timeout?: integer }
---@return cms.HttpResponse
function http.get(url, opts) end
---@param opts { url: string, method?: string, headers?: table<string,string>, body?: string, json?: table, timeout?: integer }
---@return cms.HttpResponse
function http.request(opts) end
---@param url string
---@param body any   tables are sent as JSON
---@param opts? { headers?: table<string,string>, timeout?: integer }
---@return cms.HttpResponse
function http.post(url, body, opts) end

---@class cms.log
local log = {}
---@param msg string
---@param fields? table
function log.debug(msg, fields) end
function log.info(msg, fields) end
function log.warn(msg, fields) end
function log.error(msg, fields) end

---@class cms.json
local json = {}
---@param value any
---@return string
function json.encode(value) end
---@param text string
---@return any
function json.decode(text) end
---Mark a table as a JSON array (so empty tables encode as `[]`).
---@param t? table
---@return table
function json.array(t) end

