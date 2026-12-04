-- Mock `cms` API used by `cms plugin test`. Records registrations in `registry`.
registry = { routes = {}, events = {}, jobs = {}, pages = {}, nav = {}, widgets = {}, settings = {},
  entities = {}, components = {}, permissions = {}, content_types = {}, emitted = {}, grants = {} }
__tests = {}
plugin = {}

function test(name, fn) __tests[#__tests + 1] = { name = name, fn = fn } end
function assert_eq(a, b, msg)
  if a ~= b then error((msg or "assert_eq") .. ": expected " .. tostring(b) .. ", got " .. tostring(a), 2) end
end

local function add(list, v) list[#list + 1] = v; return v end

local routes = {}
function routes.register(spec) add(registry.routes, spec) end
for _, m in ipairs({ "get", "post", "put", "patch", "delete" }) do
  routes[m] = function(path, handler, opts)
    local spec = { method = m:upper(), path = path, handler = handler }
    if opts then for k, v in pairs(opts) do spec[k] = v end end
    add(registry.routes, spec)
  end
end

local stores = {}
local function store(name)
  stores[name] = stores[name] or { rows = {}, n = 0 }
  return stores[name]
end
local function matches(row, where)
  for k, v in pairs(where or {}) do
    if type(v) == "table" then
      local x = row[k]
      if v.eq ~= nil and x ~= v.eq then return false end
      if v.ne ~= nil and x == v.ne then return false end
      if v.lt ~= nil and not (x ~= nil and x < v.lt) then return false end
      if v.lte ~= nil and not (x ~= nil and x <= v.lte) then return false end
      if v.gt ~= nil and not (x ~= nil and x > v.gt) then return false end
      if v.gte ~= nil and not (x ~= nil and x >= v.gte) then return false end
    elseif row[k] ~= v then return false end
  end
  return true
end
local db = setmetatable({}, { __index = function(t, name)
  local s = store(name)
  local api = {}
  function api.create(data)
    s.n = s.n + 1
    local row = { id = data.id or ("id-" .. s.n) }
    for k, v in pairs(data) do row[k] = v end
    s.rows[#s.rows + 1] = row
    return row
  end
  function api.find_many(opts)
    local out = {}
    for _, r in ipairs(s.rows) do if matches(r, opts and opts.where) then out[#out + 1] = r end end
    return out
  end
  function api.find_one(opts) return api.find_many(opts)[1] end
  function api.get(id) for _, r in ipairs(s.rows) do if r.id == id then return r end end end
  api.find_by_id = api.get
  function api.count(opts) return #api.find_many(opts) end
  function api.update(id, data)
    local r = api.get(id); if not r then return nil end
    for k, v in pairs(data) do r[k] = v end
    return r
  end
  function api.delete(id)
    for i, r in ipairs(s.rows) do if r.id == id then table.remove(s.rows, i); return true end end
    return false
  end
  rawset(t, name, api)
  return api
end })

local settings_values = {}
cms = {
  routes = routes,
  db = db,
  entities = { register = function(spec) add(registry.entities, spec) end },
  events = {
    on = function(name, h) add(registry.events, { name = name, handler = h }) end,
    emit = function(name, payload)
      add(registry.emitted, { name = name, payload = payload })
      for _, e in ipairs(registry.events) do if e.name == name then e.handler(payload) end end
    end,
  },
  jobs = {
    register = function(spec) add(registry.jobs, spec) end,
  },
  admin = {
    register_page = function(spec) add(registry.pages, spec) end,
    register_navigation = function(spec) add(registry.nav, spec) end,
    register_widget = function(spec) add(registry.widgets, spec) end,
  },
  ui = { register_component = function(spec) add(registry.components, spec) end },
  settings = {
    register = function(spec) add(registry.settings, spec); settings_values[spec.key] = spec.default end,
    get = function(key) return settings_values[key] end,
    set = function(key, v) settings_values[key] = v end,
  },
  permissions = { register = function(name, desc) add(registry.permissions, { name = name, description = desc }) end },
  content_types = { register = function(spec) add(registry.content_types, spec) end },
  roles = { grant = function(role, perms) add(registry.grants, { role = role, permissions = perms }) end },
  json = { array = function(t) return t or {} end, encode = function() return "{}" end, decode = function() return {} end },
  version = "mock",
  plugin_id = "mock",
  log = { debug = function() end, info = function() end, warn = function() end, error = function() end },
  http = { get = function() error("cms.http is not available in mock tests") end }
}

-- Invoke a registered route handler: call_route("GET", "/products", { query = {}, body = {...}, params = {} })
function call_route(method, path, opts)
  opts = opts or {}
  for _, r in ipairs(registry.routes) do
    if r.method == method and r.path == path then
      local result
      local ctx = {
        params = opts.params or {}, query = opts.query or {}, headers = opts.headers or {},
        user = opts.user or { id = "test-user", permissions = {} },
        body = opts.body or {},
        json = function(data, status) return { status = status or 200, body = data } end,
        error = function(status, msg) return { status = status, body = { error = msg } } end,
        status = function(code) return { status = code } end,
        text = function(s, code) return { status = code or 200, body = s } end,
        html = function(s, code) return { status = code or 200, body = s } end,
        redirect = function(url, code) return { status = code or 302, headers = { location = url } } end,
      }
      return r.handler(ctx)
    end
  end
  error("no route " .. method .. " " .. path)
end
