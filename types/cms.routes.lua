---@meta

---Request context passed to route handlers.
---@class cms.Ctx
---@field method string
---@field path string
---@field params table<string,string>  Route parameters (`/items/:id` -> params.id)
---@field query table<string,string>   Query string parameters
---@field headers table<string,string> Lower-cased request headers
---@field user cms.User|nil            Authenticated user, nil for anonymous
local Ctx = {}

---@class cms.User
---@field id string
---@field email string
---@field roles string[]
---@field permissions table<string,boolean>

---Parsed JSON request body (empty table when absent).
---@type table
Ctx.body = {}

---Respond with JSON.
---@param data any
---@param status? integer default 200
---@return cms.Response
function Ctx.json(data, status) end

---Respond with an error `{ error = message }`.
---@param status integer
---@param message string
---@return cms.Response
function Ctx.error(status, message) end

---Respond with plain text/HTML.
---@param body string
---@param status? integer
---@param content_type? string
---@return cms.Response
function Ctx.text(body, status, content_type) end

---Empty response with a status code (e.g. 204).
---@param code integer
---@return cms.Response
function Ctx.status(code) end

---HTML response.
---@param body string
---@param status? integer
---@return cms.Response
function Ctx.html(body, status) end

---Redirect.
---@param url string
---@param status? integer default 302
---@return cms.Response
function Ctx.redirect(url, status) end

---Check a permission of the current user.
---@param permission string
---@return boolean
function Ctx.can(permission) end

---@class cms.Response

---@alias cms.RouteHandler fun(ctx: cms.Ctx): cms.Response|table|nil

---@class cms.RouteSpec
---@field method "GET"|"POST"|"PUT"|"PATCH"|"DELETE"
---@field path string                Relative; mounted at /api/p/<plugin_id><path>
---@field handler cms.RouteHandler
---@field permission? string         Required permission; anonymous requests get 401. Routes without `permission`/`auth` are public.
---@field auth? boolean              Require a logged-in user (implied by `permission`)

---@class cms.routes
local routes = {}
---@param spec cms.RouteSpec
function routes.register(spec) end
---@param path string
---@param handler cms.RouteHandler
---@param opts? { permission?: string, auth?: boolean }
function routes.get(path, handler, opts) end
---@param path string
---@param handler cms.RouteHandler
---@param opts? { permission?: string, auth?: boolean }
function routes.post(path, handler, opts) end
---@param path string
---@param handler cms.RouteHandler
---@param opts? { permission?: string, auth?: boolean }
function routes.put(path, handler, opts) end
---@param path string
---@param handler cms.RouteHandler
---@param opts? { permission?: string, auth?: boolean }
function routes.patch(path, handler, opts) end
---@param path string
---@param handler cms.RouteHandler
---@param opts? { permission?: string, auth?: boolean }
function routes.delete(path, handler, opts) end
