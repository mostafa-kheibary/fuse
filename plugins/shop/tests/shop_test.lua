-- Run: ./target/debug/cms plugin test shop
local U1 = "11111111-1111-1111-1111-111111111111"
local U2 = "22222222-2222-2222-2222-222222222222"

local function route(method, path)
  for _, r in ipairs(registry.routes) do
    if r.method == method and r.path == path then return r end
  end
end

local function setup()
  cms.db.products.create({ id = U1, slug = "tee", title = "Tee", price = 2000, stock = 5, active = true, images = { "https://x/y.png" } })
  cms.db.products.create({ id = U2, slug = "hidden", title = "Hidden", price = 100, stock = 5, active = false })
  cms.db.coupons.create({ code = "TEN", kind = "percent", value = 10, active = true, used_count = 0 })
end
setup()

test("registers permissions, grants, settings, nav, widget, job", function()
  assert(#registry.permissions >= 5)
  assert_eq(registry.grants[1].role, "administrator")
  assert(#registry.settings >= 5)
  assert(#registry.nav >= 5 and registry.nav[1].group == "Shop")
  assert(#registry.pages >= 5 and #registry.widgets >= 1 and #registry.jobs >= 1)
  assert(#registry.entities == 5)
end)

test("admin routes require permissions, public routes do not", function()
  for _, r in ipairs(registry.routes) do
    if r.path:sub(1, 6) == "/admin" then
      assert(r.permission ~= nil, "unprotected admin route " .. r.method .. " " .. r.path)
    end
  end
  assert(route("GET", "/products").permission == nil)
  assert(route("POST", "/orders").permission == nil)
  assert(route("POST", "/cart/quote").permission == nil)
end)

test("quote uses DB prices, ignores client price", function()
  local r = call_route("POST", "/cart/quote", { body = { items = { { slug = "tee", qty = 2, price = 1 } }, coupon = "ten" } })
  assert_eq(r.status, 200)
  assert_eq(r.body.subtotal, 4000)
  assert_eq(r.body.discount, 400)
  assert_eq(r.body.shipping, 500)
  assert_eq(r.body.total, 4100)
  assert(r.body.coupon.valid)
end)

test("quote flags inactive products and low stock", function()
  local r = call_route("POST", "/cart/quote", { body = { items = { { slug = "hidden", qty = 1 }, { slug = "tee", qty = 50 } } } })
  assert_eq(r.body.ok, false)
  assert_eq(r.body.lines[1].ok, false)
  assert_eq(r.body.lines[2].ok, false)
end)

test("quote rejects bad input", function()
  assert_eq(call_route("POST", "/cart/quote", { body = { items = {} } }).status, 400)
  assert_eq(call_route("POST", "/cart/quote", { body = { items = { { slug = "tee", qty = 0 } } } }).status, 400)
end)

local order_body = function(extra)
  local b = { items = { { slug = "tee", qty = 2 } }, email = "a@b.com", name = "Ann",
    address = { line1 = "1 Main", city = "Town", country = "US" } }
  for k, v in pairs(extra or {}) do b[k] = v end
  return b
end

test("checkout validates required fields", function()
  assert_eq(call_route("POST", "/orders", { body = order_body({ email = "nope" }) }).status, 400)
  assert_eq(call_route("POST", "/orders", { body = order_body({ address = { line1 = "x" } }) }).status, 400)
end)

test("checkout rejects invalid coupon", function()
  assert_eq(call_route("POST", "/orders", { body = order_body({ coupon = "BOGUS" }) }).status, 422)
end)

test("checkout creates order, decrements stock, emits event", function()
  local r = call_route("POST", "/orders", { body = order_body({ coupon = "TEN" }) })
  assert_eq(r.status, 201)
  assert_eq(r.body.total, 4100)
  assert(r.body.number:match("^SH%-%d+$"))
  assert_eq(cms.db.products.find_by_id(U1).stock, 3)
  assert_eq(cms.db.coupons.find_one({ where = { code = "TEN" } }).used_count, 1)
  assert_eq(registry.emitted[#registry.emitted].name, "shop.order.created")
  _G.NUMBER = r.body.number
end)

test("checkout refuses oversell", function()
  local r = call_route("POST", "/orders", { body = order_body({ items = { { slug = "tee", qty = 4 } } }) })
  assert_eq(r.status, 409)
  assert_eq(cms.db.products.find_by_id(U1).stock, 3)
end)

test("order lookup needs matching email", function()
  local ok = call_route("GET", "/orders/:number", { params = { number = _G.NUMBER }, query = { email = "A@b.com" } })
  assert_eq(ok.status, 200)
  assert_eq(#ok.body.items, 1)
  assert_eq(call_route("GET", "/orders/:number", { params = { number = _G.NUMBER }, query = { email = "x@y.com" } }).status, 404)
  assert_eq(call_route("GET", "/orders/:number", { params = { number = _G.NUMBER }, query = {} }).status, 404)
end)

test("admin status change; cancel restocks and is terminal", function()
  local r = call_route("PUT", "/admin/orders/:id/status", { params = { id = _G.NUMBER }, body = { status = "paid" } })
  assert_eq(r.status, 200)
  assert_eq(r.body.status, "paid")
  assert_eq(call_route("PUT", "/admin/orders/:id/status", { params = { id = _G.NUMBER }, body = { status = "bogus" } }).status, 400)
  call_route("PUT", "/admin/orders/:id/status", { params = { id = _G.NUMBER }, body = { status = "cancelled" } })
  assert_eq(cms.db.products.find_by_id(U1).stock, 5)
  assert_eq(call_route("PUT", "/admin/orders/:id/status", { params = { id = _G.NUMBER }, body = { status = "paid" } }).status, 409)
end)

test("admin product create validates and rejects duplicate slug", function()
  assert_eq(call_route("POST", "/admin/products", { body = { title = "X", price = -1 } }).status, 400)
  local r = call_route("POST", "/admin/products", { body = { title = "New Thing", price = 1234, stock = 3 } })
  assert_eq(r.status, 201)
  assert_eq(r.body.slug, "new-thing")
  assert_eq(call_route("POST", "/admin/products", { body = { title = "New Thing", price = 1 } }).status, 409)
end)

test("seed is idempotent", function()
  plugin.activate()
  local n = cms.db.products.count({})
  plugin.activate()
  assert_eq(cms.db.products.count({}), n)
  assert_eq(cms.db.categories.count({}), 3)
  assert(cms.db.coupons.find_one({ where = { code = "WELCOME10" } }))
end)
