-- Shop plugin for Fuse CMS. See README.md for the public API contract.
-- Money is always integer minor units (cents). Client-sent prices are never used.

local PID = "shop"
local P = {
  products = "shop.products.manage",
  categories = "shop.categories.manage",
  coupons = "shop.coupons.manage",
  orders = "shop.orders.manage",
  stats = "shop.stats.view",
  settings = "shop.settings.manage",
}
local STATUSES = { pending = true, paid = true, shipped = true, cancelled = true }
local LOW_STOCK = 5
local MAX_LINES, MAX_QTY = 50, 99

-- ------------------------------------------------------------------ entities

cms.entities.register({ name = "categories", fields = {
  name = { type = "string", required = true },
  slug = { type = "string", required = true, unique = true },
  description = { type = "text" },
  image = { type = "text" },
  position = { type = "integer", default = 0 },
} })

cms.entities.register({ name = "products", fields = {
  slug = { type = "string", required = true, unique = true },
  title = { type = "string", required = true },
  description = { type = "text" },
  price = { type = "integer", required = true, default = 0 },
  compare_at_price = { type = "integer" },
  sku = { type = "string" },
  stock = { type = "integer", required = true, default = 0 },
  images = { type = "json", default = {} },
  category_id = { type = "string", default = "" },
  featured = { type = "boolean", default = false },
  active = { type = "boolean", default = true },
} })

cms.entities.register({ name = "coupons", fields = {
  code = { type = "string", required = true, unique = true },
  kind = { type = "string", required = true, default = "percent" },
  value = { type = "integer", required = true, default = 0 },
  min_subtotal = { type = "integer", default = 0 },
  max_uses = { type = "integer" },
  used_count = { type = "integer", default = 0 },
  active = { type = "boolean", default = true },
} })

cms.entities.register({ name = "orders", fields = {
  number = { type = "string", required = true, unique = true },
  email = { type = "string", required = true },
  name = { type = "string", required = true },
  address = { type = "json", default = {} },
  status = { type = "string", required = true, default = "pending" },
  subtotal = { type = "integer", default = 0 },
  discount = { type = "integer", default = 0 },
  shipping = { type = "integer", default = 0 },
  tax = { type = "integer", default = 0 },
  total = { type = "integer", default = 0 },
  coupon_code = { type = "string" },
  currency = { type = "string", default = "USD" },
  notes = { type = "text" },
} })

cms.entities.register({ name = "order_items", fields = {
  order_id = { type = "uuid", required = true },
  product_id = { type = "uuid" },
  slug = { type = "string" },
  title = { type = "string", required = true },
  price = { type = "integer", required = true, default = 0 },
  qty = { type = "integer", required = true, default = 1 },
  line_total = { type = "integer", default = 0 },
} })

-- ------------------------------------------------------------------ settings & permissions

cms.settings.register({ key = "shop.store_name", label = "Store name", type = "text", default = "Fuse Shop" })
cms.settings.register({ key = "shop.currency", label = "Currency (ISO code)", type = "text", default = "USD" })
cms.settings.register({ key = "shop.tax_rate", label = "Tax rate (%)", type = "number", default = 0 })
cms.settings.register({ key = "shop.shipping_flat", label = "Flat shipping (cents)", type = "number", default = 500 })
cms.settings.register({ key = "shop.free_shipping_over", label = "Free shipping over (cents, 0 = off)", type = "number", default = 5000 })

cms.permissions.register(P.products, "Create, edit and delete shop products")
cms.permissions.register(P.categories, "Manage shop categories")
cms.permissions.register(P.coupons, "Manage shop coupons")
cms.permissions.register(P.orders, "View and update shop orders")
cms.permissions.register(P.stats, "View shop dashboard statistics")
cms.permissions.register(P.settings, "Change shop settings")
cms.roles.grant("administrator", { P.products, P.categories, P.coupons, P.orders, P.stats, P.settings })

-- ------------------------------------------------------------------ helpers

local function to_int(v)
  if type(v) == "string" then v = tonumber(v) end
  if type(v) ~= "number" then return nil end
  if v ~= v or v == math.huge or v == -math.huge then return nil end
  if v ~= math.floor(v) then return nil end
  return math.tointeger(v)
end

local function trim(s)
  if type(s) ~= "string" then return "" end
  return (s:gsub("^%s+", ""):gsub("%s+$", ""))
end

local function slugify(s)
  s = trim(s):lower():gsub("[^%w]+", "-"):gsub("^%-+", ""):gsub("%-+$", "")
  return s:sub(1, 80)
end

local function num_setting(key, default)
  local v = tonumber(cms.settings.get(key))
  if v == nil then return default end
  return v
end

local function config()
  return {
    store_name = cms.settings.get("shop.store_name") or "Fuse Shop",
    currency = cms.settings.get("shop.currency") or "USD",
    tax_rate = num_setting("shop.tax_rate", 0),
    shipping_flat = math.floor(num_setting("shop.shipping_flat", 500)),
    free_shipping_over = math.floor(num_setting("shop.free_shipping_over", 0)),
  }
end

local function err(ctx, status, msg) return ctx.error(status, msg) end

local function is_uuid(s)
  return type(s) == "string" and s:match("^%x%x%x%x%x%x%x%x%-%x%x%x%x%-%x%x%x%x%-%x%x%x%x%-%x%x%x%x%x%x%x%x%x%x%x%x$") ~= nil
end

local function page_args(ctx, default, max)
  local limit = to_int(ctx.query.limit) or default
  if limit < 1 then limit = default end
  if limit > max then limit = max end
  local offset = to_int(ctx.query.offset) or 0
  if offset < 0 then offset = 0 end
  return limit, offset
end

local function like_escape(s)
  return (s:gsub("([\\%%_])", "\\%1"))
end

local function truthy(v)
  return v == true or v == "1" or v == "true" or v == 1
end

local function categories_map()
  local map = {}
  for _, c in ipairs(cms.db.categories.find_many({ limit = 1000 })) do map[c.id] = c end
  return map
end

local function present_product(p, cats)
  local cat = nil
  if p.category_id and p.category_id ~= "" and cats then
    local c = cats[p.category_id]
    if c then cat = { id = c.id, slug = c.slug, name = c.name } end
  end
  local cmp = p.compare_at_price
  if cmp == 0 then cmp = nil end
  local stock = p.stock or 0
  return {
    id = p.id, slug = p.slug, title = p.title, description = p.description or "",
    price = p.price or 0, compare_at_price = cmp, sku = p.sku, stock = stock,
    in_stock = stock > 0, images = cms.json.array(p.images or {}),
    category_id = (p.category_id ~= "" and p.category_id) or nil, category = cat,
    featured = p.featured and true or false, active = p.active and true or false,
    created_at = p.created_at, updated_at = p.updated_at,
  }
end

local function present_category(c, count)
  return { id = c.id, slug = c.slug, name = c.name, description = c.description or "",
    image = c.image, position = c.position or 0, product_count = count }
end

local function present_coupon(c)
  return { id = c.id, code = c.code, kind = c.kind, value = c.value, min_subtotal = c.min_subtotal or 0,
    max_uses = (c.max_uses and c.max_uses > 0) and c.max_uses or nil, used_count = c.used_count or 0,
    active = c.active and true or false, created_at = c.created_at }
end

local function order_items(order_id)
  local out = cms.json.array({})
  for _, it in ipairs(cms.db.order_items.find_many({ where = { order_id = order_id }, order_by = "created_at asc", limit = 200 })) do
    out[#out + 1] = { product_id = it.product_id, slug = it.slug, title = it.title, price = it.price, qty = it.qty, line_total = it.line_total }
  end
  return out
end

local function present_order(o, with_items)
  local r = {
    id = o.id, number = o.number, status = o.status, email = o.email, name = o.name,
    address = o.address or {}, notes = o.notes, subtotal = o.subtotal, discount = o.discount or 0,
    shipping = o.shipping, tax = o.tax, total = o.total, coupon_code = o.coupon_code,
    currency = o.currency, created_at = o.created_at, updated_at = o.updated_at,
  }
  if with_items then r.items = order_items(o.id) end
  return r
end

-- ------------------------------------------------------------------ pricing

local function find_coupon(code)
  code = trim(code):upper()
  if code == "" then return nil end
  return cms.db.coupons.find_one({ where = { code = code } })
end

-- Returns discount (cents) and nil, or 0 and an error message.
local function coupon_discount(coupon, subtotal)
  if not coupon or not coupon.active then return 0, "This coupon is not valid" end
  if coupon.max_uses and coupon.max_uses > 0 and (coupon.used_count or 0) >= coupon.max_uses then
    return 0, "This coupon has been fully redeemed"
  end
  if (coupon.min_subtotal or 0) > subtotal then return 0, "Order total is too low for this coupon" end
  local d
  if coupon.kind == "fixed" then d = coupon.value or 0
  else d = math.floor(subtotal * math.min(coupon.value or 0, 100) / 100 + 0.5) end
  if d > subtotal then d = subtotal end
  if d < 0 then d = 0 end
  return d, nil
end

-- Resolve cart lines from DB only. Returns result table (see README) and internal `resolved` list.
local function price_cart(body)
  local cfg = config()
  local items = body.items
  if type(items) ~= "table" or #items == 0 then return nil, "items must be a non-empty list" end
  if #items > MAX_LINES then return nil, "too many cart lines" end
  local merged, order = {}, {}
  for _, it in ipairs(items) do
    if type(it) ~= "table" then return nil, "invalid cart line" end
    local qty = to_int(it.qty)
    if not qty or qty < 1 or qty > MAX_QTY then return nil, "qty must be an integer between 1 and " .. MAX_QTY end
    local key
    if type(it.product_id) == "string" and it.product_id ~= "" then
      if not is_uuid(it.product_id) then return nil, "invalid product_id" end
      key = "id:" .. it.product_id
    elseif type(it.slug) == "string" and it.slug ~= "" then key = "slug:" .. it.slug
    else return nil, "each item needs product_id or slug" end
    if merged[key] then merged[key].qty = merged[key].qty + qty
    else merged[key] = { ref = it, qty = qty, key = key }; order[#order + 1] = key end
  end

  local lines, resolved, issues = {}, {}, {}
  local subtotal = 0
  for _, key in ipairs(order) do
    local m = merged[key]
    local p
    if key:sub(1, 3) == "id:" then p = cms.db.products.find_by_id(m.ref.product_id)
    else p = cms.db.products.find_one({ where = { slug = m.ref.slug } }) end
    local line
    if not p or not p.active then
      line = { product_id = m.ref.product_id, slug = m.ref.slug, title = m.ref.slug or "Unknown product", unit_price = 0,
        qty = m.qty, line_total = 0, available = 0, ok = false, issue = "Unavailable" }
      issues[#issues + 1] = (line.title) .. ": unavailable"
    else
      local stock = p.stock or 0
      local img = p.images and p.images[1] or nil
      local total = (p.price or 0) * m.qty
      line = { product_id = p.id, slug = p.slug, title = p.title, image = img, unit_price = p.price or 0,
        qty = m.qty, line_total = total, available = stock, ok = true }
      if stock < m.qty then
        line.ok = false
        line.issue = stock <= 0 and "Out of stock" or ("Only " .. stock .. " left")
        issues[#issues + 1] = p.title .. ": " .. line.issue
      else
        subtotal = subtotal + total
        resolved[#resolved + 1] = { product = p, qty = m.qty, total = total }
      end
    end
    lines[#lines + 1] = line
  end

  local discount, coupon_info, coupon_row = 0, nil, nil
  if type(body.coupon) == "string" and trim(body.coupon) ~= "" then
    coupon_row = find_coupon(body.coupon)
    local d, cerr = coupon_discount(coupon_row, subtotal)
    discount = d
    coupon_info = { code = trim(body.coupon):upper(), valid = cerr == nil, message = cerr, discount = d }
  end

  local after = subtotal - discount
  local shipping = 0
  if #resolved > 0 then
    shipping = cfg.shipping_flat
    if cfg.free_shipping_over > 0 and after >= cfg.free_shipping_over then shipping = 0 end
  end
  local tax = math.floor(after * cfg.tax_rate / 100 + 0.5)
  local result = {
    currency = cfg.currency, lines = lines, subtotal = subtotal, discount = discount,
    shipping = shipping, tax = tax, total = after + shipping + tax,
    coupon = coupon_info, ok = #issues == 0, issues = cms.json.array(issues),
  }
  return result, nil, resolved, coupon_row
end

-- ------------------------------------------------------------------ public routes

cms.routes.get("/config", function(ctx)
  return ctx.json(config())
end)

cms.routes.get("/categories", function(ctx)
  local out = cms.json.array({})
  local cats = cms.db.categories.find_many({ order_by = { "position asc", "name asc" }, limit = 1000 })
  for _, c in ipairs(cats) do
    local n = cms.db.products.count({ where = { category_id = c.id, active = true } })
    out[#out + 1] = present_category(c, n)
  end
  return ctx.json(out)
end)

local SORTS = { newest = "created_at desc", price_asc = "price asc", price_desc = "price desc", title = "title asc" }

local function list_products(ctx, admin)
  local where = {}
  if not admin then where.active = true end
  local q = trim(ctx.query.q)
  if q ~= "" then where.title = { ilike = "%" .. like_escape(q) .. "%" } end
  if ctx.query.featured ~= nil and ctx.query.featured ~= "" then where.featured = truthy(ctx.query.featured) end
  if admin and ctx.query.active ~= nil and ctx.query.active ~= "" then where.active = truthy(ctx.query.active) end
  local cats = categories_map()
  local cslug = trim(ctx.query.category)
  if cslug ~= "" then
    local found
    for _, c in pairs(cats) do if c.slug == cslug then found = c end end
    if not found then
      local limit, offset = page_args(ctx, 24, 100)
      return ctx.json({ items = cms.json.array({}), total = 0, limit = limit, offset = offset })
    end
    where.category_id = found.id
  end
  local limit, offset = page_args(ctx, admin and 50 or 24, 100)
  local order = SORTS[ctx.query.sort or "newest"] or SORTS.newest
  local rows = cms.db.products.find_many({ where = where, order_by = order, limit = limit, offset = offset })
  local items = cms.json.array({})
  for _, p in ipairs(rows) do items[#items + 1] = present_product(p, cats) end
  return ctx.json({ items = items, total = cms.db.products.count({ where = where }), limit = limit, offset = offset })
end

cms.routes.get("/products", function(ctx) return list_products(ctx, false) end)

cms.routes.get("/products/:slug", function(ctx)
  local p = cms.db.products.find_one({ where = { slug = ctx.params.slug } })
  if not p or not p.active then return err(ctx, 404, "Product not found") end
  local cats = categories_map()
  local out = present_product(p, cats)
  out.related = cms.json.array({})
  if p.category_id and p.category_id ~= "" then
    local rel = cms.db.products.find_many({ where = { category_id = p.category_id, active = true }, order_by = "created_at desc", limit = 5 })
    for _, r in ipairs(rel) do
      if r.id ~= p.id and #out.related < 4 then out.related[#out.related + 1] = present_product(r, cats) end
    end
  end
  return ctx.json(out)
end)

cms.routes.post("/cart/quote", function(ctx)
  local result, e = price_cart(ctx.body or {})
  if not result then return err(ctx, 400, e) end
  return ctx.json(result)
end)

local function valid_email(s)
  return type(s) == "string" and #s <= 200 and s:match("^[^%s@]+@[^%s@]+%.[^%s@]+$") ~= nil
end

local function clean_address(a)
  if type(a) ~= "table" then return nil, "address is required" end
  local out = {}
  for _, k in ipairs({ "line1", "line2", "city", "state", "postal_code", "country", "phone" }) do
    local v = a[k]
    if v ~= nil and type(v) ~= "string" then return nil, "address." .. k .. " must be a string" end
    out[k] = trim(v or ""):sub(1, 200)
  end
  if out.line1 == "" then return nil, "address.line1 is required" end
  if out.city == "" then return nil, "address.city is required" end
  return out
end

local function new_order_number()
  return string.format("SH-%06d", math.random(100000, 999999))
end

local function restore_stock(reserved)
  for _, r in ipairs(reserved) do
    local cur = cms.db.products.find_by_id(r.id)
    if cur then cms.db.products.update(r.id, { stock = (cur.stock or 0) + r.qty }) end
  end
end

cms.routes.post("/orders", function(ctx)
  local body = ctx.body or {}
  local email = trim(body.email)
  local name = trim(body.name)
  if not valid_email(email) then return err(ctx, 400, "A valid email is required") end
  if name == "" or #name > 200 then return err(ctx, 400, "name is required") end
  local address, aerr = clean_address(body.address)
  if not address then return err(ctx, 400, aerr) end
  local notes = body.notes
  if notes ~= nil and type(notes) ~= "string" then return err(ctx, 400, "notes must be a string") end

  local priced, perr, resolved, coupon_row = price_cart(body)
  if not priced then return err(ctx, 400, perr) end
  if not priced.ok then return ctx.json({ error = "Some items are unavailable", issues = priced.issues }, 409) end
  if priced.coupon and not priced.coupon.valid then return err(ctx, 422, priced.coupon.message) end

  -- Reserve stock (read-check-write with post-check; see README limitations).
  local reserved = {}
  for _, r in ipairs(resolved) do
    local cur = cms.db.products.find_by_id(r.product.id)
    local stock = cur and cur.stock or 0
    local ok = cur and cur.active and stock >= r.qty
    if ok then
      local upd = cms.db.products.update(cur.id, { stock = stock - r.qty })
      if upd and (upd.stock or 0) < 0 then ok = false end
      reserved[#reserved + 1] = { id = cur.id, qty = r.qty }
    end
    if not ok then
      restore_stock(reserved)
      return ctx.json({ error = "Some items just went out of stock", issues = cms.json.array({ r.product.title .. ": out of stock" }) }, 409)
    end
  end

  local order
  for _ = 1, 8 do
    local okc, res = pcall(cms.db.orders.create, {
      number = new_order_number(), email = email, name = name, address = address, status = "pending",
      subtotal = priced.subtotal, discount = priced.discount, shipping = priced.shipping, tax = priced.tax,
      total = priced.total, coupon_code = priced.coupon and priced.coupon.code or nil,
      currency = priced.currency, notes = notes,
    })
    if okc then order = res; break end
  end
  if not order then
    restore_stock(reserved)
    return err(ctx, 500, "Could not create the order, please retry")
  end

  local ev_items = {}
  for _, r in ipairs(resolved) do
    cms.db.order_items.create({
      order_id = order.id, product_id = r.product.id, slug = r.product.slug, title = r.product.title,
      price = r.product.price or 0, qty = r.qty, line_total = r.total,
    })
    ev_items[#ev_items + 1] = { slug = r.product.slug, title = r.product.title, qty = r.qty, price = r.product.price or 0 }
  end
  if coupon_row then cms.db.coupons.update(coupon_row.id, { used_count = (coupon_row.used_count or 0) + 1 }) end

  cms.events.emit("shop.order.created", {
    number = order.number, email = email, total = order.total, currency = order.currency, items = ev_items,
  })
  local pub = present_order(order, false)
  pub.id = nil; pub.address = nil; pub.name = nil; pub.notes = nil; pub.updated_at = nil
  return ctx.json({ order = pub, number = order.number, total = order.total, currency = order.currency, status = order.status }, 201)
end)

cms.routes.get("/orders/:number", function(ctx)
  local email = trim(ctx.query.email):lower()
  local number = trim(ctx.params.number):upper()
  local o = cms.db.orders.find_one({ where = { number = number } })
  if not o or email == "" or trim(o.email):lower() ~= email then return err(ctx, 404, "Order not found") end
  local out = present_order(o, true)
  out.id = nil
  return ctx.json(out)
end)

-- ------------------------------------------------------------------ admin: products

local function safe(fn, ...)
  local ok, res = pcall(fn, ...)
  return ok, res
end

local function clean_images(v)
  if type(v) ~= "table" then return nil, "images must be a list of URLs" end
  local out = {}
  for _, u in ipairs(v) do
    if type(u) ~= "string" then return nil, "images must be strings" end
    u = trim(u)
    if u ~= "" then
      if #u > 4000 then return nil, "image URL too long" end
      if not (u:match("^https?://") or u:match("^/") or u:match("^data:image/")) then return nil, "invalid image URL: " .. u:sub(1, 40) end
      out[#out + 1] = u
    end
  end
  if #out > 12 then return nil, "at most 12 images" end
  return cms.json.array(out)
end

-- Validate product input. `partial` = update (only provided keys). Returns data or nil, message.
local function product_data(b, partial)
  local d = {}
  if b.title ~= nil or not partial then
    local t = trim(b.title)
    if t == "" or #t > 200 then return nil, "title is required (max 200 chars)" end
    d.title = t
  end
  if b.slug ~= nil or (not partial and d.title) then
    local s = slugify(b.slug ~= nil and b.slug ~= "" and b.slug or d.title or "")
    if s == "" then return nil, "slug is invalid" end
    d.slug = s
  end
  if b.description ~= nil then
    if type(b.description) ~= "string" then return nil, "description must be a string" end
    d.description = b.description:sub(1, 20000)
  end
  if b.price ~= nil or not partial then
    local n = to_int(b.price)
    if not n or n < 0 or n > 100000000 then return nil, "price must be a non-negative integer (cents)" end
    d.price = n
  end
  if b.compare_at_price ~= nil then
    local n = b.compare_at_price == "" and 0 or to_int(b.compare_at_price)
    if not n or n < 0 then return nil, "compare_at_price must be a non-negative integer (cents), 0 = none" end
    d.compare_at_price = n
  end
  if b.sku ~= nil then
    if type(b.sku) ~= "string" then return nil, "sku must be a string" end
    d.sku = b.sku:sub(1, 100)
  end
  if b.stock ~= nil or not partial then
    local n = to_int(b.stock == nil and 0 or b.stock)
    if not n or n < 0 or n > 10000000 then return nil, "stock must be a non-negative integer" end
    d.stock = n
  end
  if b.images ~= nil then
    local imgs, e = clean_images(b.images)
    if not imgs then return nil, e end
    d.images = imgs
  end
  if b.category_id ~= nil then
    if b.category_id ~= "" then
      if not is_uuid(b.category_id) or not cms.db.categories.find_by_id(b.category_id) then return nil, "unknown category_id" end
    end
    d.category_id = b.category_id
  end
  if b.featured ~= nil then d.featured = truthy(b.featured) end
  if b.active ~= nil then d.active = truthy(b.active) end
  return d
end

cms.routes.get("/admin/products", function(ctx) return list_products(ctx, true) end, { permission = P.products })

cms.routes.get("/admin/products/:id", function(ctx)
  if not is_uuid(ctx.params.id) then return err(ctx, 404, "Not found") end
  local p = cms.db.products.find_by_id(ctx.params.id)
  if not p then return err(ctx, 404, "Not found") end
  return ctx.json(present_product(p, categories_map()))
end, { permission = P.products })

local function slug_taken(entity, field, value, except_id)
  local row = cms.db[entity].find_one({ where = { [field] = value } })
  return row ~= nil and row.id ~= except_id
end

cms.routes.post("/admin/products", function(ctx)
  local d, e = product_data(ctx.body or {}, false)
  if not d then return err(ctx, 400, e) end
  if slug_taken("products", "slug", d.slug) then return err(ctx, 409, "A product with this slug already exists") end
  d.images = d.images or cms.json.array({})
  local ok, res = safe(cms.db.products.create, d)
  if not ok then return err(ctx, 409, "Could not create product: " .. tostring(res)) end
  return ctx.json(present_product(res, categories_map()), 201)
end, { permission = P.products })

cms.routes.put("/admin/products/:id", function(ctx)
  if not is_uuid(ctx.params.id) then return err(ctx, 404, "Not found") end
  local cur = cms.db.products.find_by_id(ctx.params.id)
  if not cur then return err(ctx, 404, "Not found") end
  local d, e = product_data(ctx.body or {}, true)
  if not d then return err(ctx, 400, e) end
  if d.slug and slug_taken("products", "slug", d.slug, cur.id) then return err(ctx, 409, "A product with this slug already exists") end
  local res = cur
  if next(d) ~= nil then
    local ok, r = safe(cms.db.products.update, cur.id, d)
    if not ok then return err(ctx, 409, "Could not update product: " .. tostring(r)) end
    res = r
  end
  if d.stock and d.stock <= LOW_STOCK and d.stock < (cur.stock or 0) then
    cms.events.emit("shop.stock.low", { slug = res.slug, title = res.title, stock = d.stock })
  end
  return ctx.json(present_product(res, categories_map()))
end, { permission = P.products })

cms.routes.delete("/admin/products/:id", function(ctx)
  if not is_uuid(ctx.params.id) then return err(ctx, 404, "Not found") end
  if not cms.db.products.delete(ctx.params.id) then return err(ctx, 404, "Not found") end
  return ctx.json({ deleted = true })
end, { permission = P.products })

-- ------------------------------------------------------------------ admin: categories

cms.routes.get("/admin/categories", function(ctx)
  local out = cms.json.array({})
  for _, c in ipairs(cms.db.categories.find_many({ order_by = { "position asc", "name asc" }, limit = 1000 })) do
    out[#out + 1] = present_category(c, cms.db.products.count({ where = { category_id = c.id } }))
  end
  return ctx.json({ items = out, total = #out })
end, { permission = P.categories })

local function category_data(b, partial)
  local d = {}
  if b.name ~= nil or not partial then
    local n = trim(b.name)
    if n == "" or #n > 120 then return nil, "name is required" end
    d.name = n
  end
  if b.slug ~= nil or (not partial and d.name) then
    local s = slugify(b.slug ~= nil and b.slug ~= "" and b.slug or d.name or "")
    if s == "" then return nil, "slug is invalid" end
    d.slug = s
  end
  for _, k in ipairs({ "description", "image" }) do
    if b[k] ~= nil then
      if type(b[k]) ~= "string" then return nil, k .. " must be a string" end
      d[k] = b[k]:sub(1, 4000)
    end
  end
  if b.position ~= nil then
    local n = to_int(b.position)
    if not n then return nil, "position must be an integer" end
    d.position = n
  end
  return d
end

cms.routes.get("/admin/categories/:id", function(ctx)
  if not is_uuid(ctx.params.id) then return err(ctx, 404, "Not found") end
  local c = cms.db.categories.find_by_id(ctx.params.id)
  if not c then return err(ctx, 404, "Not found") end
  return ctx.json(present_category(c, cms.db.products.count({ where = { category_id = c.id } })))
end, { permission = P.categories })

cms.routes.post("/admin/categories", function(ctx)
  local d, e = category_data(ctx.body or {}, false)
  if not d then return err(ctx, 400, e) end
  if slug_taken("categories", "slug", d.slug) then return err(ctx, 409, "A category with this slug already exists") end
  local ok, res = safe(cms.db.categories.create, d)
  if not ok then return err(ctx, 409, "Could not create category: " .. tostring(res)) end
  return ctx.json(present_category(res, 0), 201)
end, { permission = P.categories })

cms.routes.put("/admin/categories/:id", function(ctx)
  if not is_uuid(ctx.params.id) then return err(ctx, 404, "Not found") end
  local cur = cms.db.categories.find_by_id(ctx.params.id)
  if not cur then return err(ctx, 404, "Not found") end
  local d, e = category_data(ctx.body or {}, true)
  if not d then return err(ctx, 400, e) end
  if d.slug and slug_taken("categories", "slug", d.slug, cur.id) then return err(ctx, 409, "A category with this slug already exists") end
  local res = cur
  if next(d) ~= nil then
    local ok, r = safe(cms.db.categories.update, cur.id, d)
    if not ok then return err(ctx, 409, "Could not update category: " .. tostring(r)) end
    res = r
  end
  return ctx.json(present_category(res, cms.db.products.count({ where = { category_id = cur.id } })))
end, { permission = P.categories })

cms.routes.delete("/admin/categories/:id", function(ctx)
  if not is_uuid(ctx.params.id) then return err(ctx, 404, "Not found") end
  local id = ctx.params.id
  if not cms.db.categories.find_by_id(id) then return err(ctx, 404, "Not found") end
  for _, p in ipairs(cms.db.products.find_many({ where = { category_id = id }, limit = 1000 })) do
    cms.db.products.update(p.id, { category_id = "" })
  end
  cms.db.categories.delete(id)
  return ctx.json({ deleted = true })
end, { permission = P.categories })

-- ------------------------------------------------------------------ admin: coupons

local function coupon_data(b, partial)
  local d = {}
  if b.code ~= nil or not partial then
    local c = trim(b.code):upper()
    if not c:match("^[A-Z0-9_%-]+$") or #c > 40 then return nil, "code must be 1-40 chars: letters, digits, - or _" end
    d.code = c
  end
  if b.kind ~= nil or not partial then
    local k = b.kind or "percent"
    if k ~= "percent" and k ~= "fixed" then return nil, "kind must be percent or fixed" end
    d.kind = k
  end
  if b.value ~= nil or not partial then
    local v = to_int(b.value)
    if not v or v < 0 then return nil, "value must be a non-negative integer" end
    d.value = v
  end
  local kind = d.kind or b.kind
  if kind == "percent" and d.value and d.value > 100 then return nil, "percent value must be 0-100" end
  for _, k in ipairs({ "min_subtotal", "max_uses" }) do
    if b[k] ~= nil then
      local v = b[k] == "" and 0 or to_int(b[k])
      if not v or v < 0 then return nil, k .. " must be a non-negative integer" end
      d[k] = v
    end
  end
  if b.active ~= nil then d.active = truthy(b.active) end
  return d
end

cms.routes.get("/admin/coupons", function(ctx)
  local limit, offset = page_args(ctx, 50, 200)
  local out = cms.json.array({})
  for _, c in ipairs(cms.db.coupons.find_many({ order_by = "created_at desc", limit = limit, offset = offset })) do out[#out + 1] = present_coupon(c) end
  return ctx.json({ items = out, total = cms.db.coupons.count({}) })
end, { permission = P.coupons })

cms.routes.get("/admin/coupons/:id", function(ctx)
  if not is_uuid(ctx.params.id) then return err(ctx, 404, "Not found") end
  local c = cms.db.coupons.find_by_id(ctx.params.id)
  if not c then return err(ctx, 404, "Not found") end
  return ctx.json(present_coupon(c))
end, { permission = P.coupons })

cms.routes.post("/admin/coupons", function(ctx)
  local d, e = coupon_data(ctx.body or {}, false)
  if not d then return err(ctx, 400, e) end
  if slug_taken("coupons", "code", d.code) then return err(ctx, 409, "A coupon with this code already exists") end
  local ok, res = safe(cms.db.coupons.create, d)
  if not ok then return err(ctx, 409, "Could not create coupon: " .. tostring(res)) end
  return ctx.json(present_coupon(res), 201)
end, { permission = P.coupons })

cms.routes.put("/admin/coupons/:id", function(ctx)
  if not is_uuid(ctx.params.id) then return err(ctx, 404, "Not found") end
  local cur = cms.db.coupons.find_by_id(ctx.params.id)
  if not cur then return err(ctx, 404, "Not found") end
  local b = ctx.body or {}
  if b.kind == nil then b.kind = cur.kind end
  local d, e = coupon_data(b, true)
  if not d then return err(ctx, 400, e) end
  if d.code and slug_taken("coupons", "code", d.code, cur.id) then return err(ctx, 409, "A coupon with this code already exists") end
  local res = cur
  if next(d) ~= nil then
    local ok, r = safe(cms.db.coupons.update, cur.id, d)
    if not ok then return err(ctx, 409, "Could not update coupon: " .. tostring(r)) end
    res = r
  end
  return ctx.json(present_coupon(res))
end, { permission = P.coupons })

cms.routes.delete("/admin/coupons/:id", function(ctx)
  if not is_uuid(ctx.params.id) then return err(ctx, 404, "Not found") end
  if not cms.db.coupons.delete(ctx.params.id) then return err(ctx, 404, "Not found") end
  return ctx.json({ deleted = true })
end, { permission = P.coupons })

-- ------------------------------------------------------------------ admin: orders

cms.routes.get("/admin/orders", function(ctx)
  local where = {}
  local st = trim(ctx.query.status)
  if st ~= "" then
    if not STATUSES[st] then return err(ctx, 400, "invalid status") end
    where.status = st
  end
  local q = trim(ctx.query.q)
  if q ~= "" then
    if q:find("@", 1, true) then where.email = { ilike = "%" .. like_escape(q) .. "%" }
    else where.number = { ilike = "%" .. like_escape(q) .. "%" } end
  end
  local limit, offset = page_args(ctx, 50, 200)
  local out = cms.json.array({})
  for _, o in ipairs(cms.db.orders.find_many({ where = where, order_by = "created_at desc", limit = limit, offset = offset })) do
    out[#out + 1] = present_order(o, false)
  end
  return ctx.json({ items = out, total = cms.db.orders.count({ where = where }), limit = limit, offset = offset })
end, { permission = P.orders })

local function find_order(ref)
  if is_uuid(ref) then return cms.db.orders.find_by_id(ref) end
  return cms.db.orders.find_one({ where = { number = trim(ref):upper() } })
end

cms.routes.get("/admin/orders/:id", function(ctx)
  local o = find_order(ctx.params.id)
  if not o then return err(ctx, 404, "Not found") end
  return ctx.json(present_order(o, true))
end, { permission = P.orders })

cms.routes.put("/admin/orders/:id/status", function(ctx)
  local o = find_order(ctx.params.id)
  if not o then return err(ctx, 404, "Not found") end
  local to = (ctx.body or {}).status
  if type(to) ~= "string" or not STATUSES[to] then return err(ctx, 400, "status must be pending, paid, shipped or cancelled") end
  local from = o.status
  if from == "cancelled" and to ~= "cancelled" then return err(ctx, 409, "Cancelled orders cannot be reopened") end
  local res = o
  if from ~= to then
    res = cms.db.orders.update(o.id, { status = to })
    if to == "cancelled" then
      for _, it in ipairs(cms.db.order_items.find_many({ where = { order_id = o.id }, limit = 200 })) do
        if it.product_id then
          local p = cms.db.products.find_by_id(it.product_id)
          if p then cms.db.products.update(p.id, { stock = (p.stock or 0) + (it.qty or 0) }) end
        end
      end
    end
    cms.events.emit("shop.order.status_changed", { number = o.number, from = from, to = to })
  end
  return ctx.json(present_order(res, true))
end, { permission = P.orders })

-- ------------------------------------------------------------------ admin: stats & settings

cms.routes.get("/admin/stats", function(ctx)
  local counts = { pending = 0, paid = 0, shipped = 0, cancelled = 0 }
  local revenue, orders_total = 0, 0
  for st, _ in pairs(counts) do counts[st] = cms.db.orders.count({ where = { status = st } }) end
  for _, n in pairs(counts) do orders_total = orders_total + n end
  local recent_rows = cms.db.orders.find_many({ order_by = "created_at desc", limit = 200 })
  local recent = cms.json.array({})
  for i, o in ipairs(recent_rows) do
    if i <= 8 then recent[#recent + 1] = present_order(o, false) end
  end
  -- Revenue over non-cancelled orders (up to the latest 1000).
  local rows = cms.db.orders.find_many({ where = { status = { ne = "cancelled" } }, order_by = "created_at desc", limit = 1000 })
  for _, o in ipairs(rows) do revenue = revenue + (o.total or 0) end
  local avg = #rows > 0 and math.floor(revenue / #rows + 0.5) or 0

  local sold = {}
  for _, it in ipairs(cms.db.order_items.find_many({ order_by = "created_at desc", limit = 1000 })) do
    local k = it.slug or it.title
    sold[k] = sold[k] or { slug = it.slug, title = it.title, qty = 0, revenue = 0 }
    sold[k].qty = sold[k].qty + (it.qty or 0)
    sold[k].revenue = sold[k].revenue + (it.line_total or 0)
  end
  local top = {}
  for _, v in pairs(sold) do top[#top + 1] = v end
  table.sort(top, function(a, b) return a.qty > b.qty end)
  local top_products = cms.json.array({})
  for i = 1, math.min(5, #top) do top_products[i] = top[i] end

  local low = cms.json.array({})
  for _, p in ipairs(cms.db.products.find_many({ where = { stock = { lte = LOW_STOCK }, active = true }, order_by = "stock asc", limit = 10 })) do
    low[#low + 1] = { id = p.id, slug = p.slug, title = p.title, stock = p.stock }
  end
  return ctx.json({
    currency = config().currency, orders_total = orders_total, orders_by_status = counts, revenue = revenue,
    average_order_value = avg, products = cms.db.products.count({}), active_products = cms.db.products.count({ where = { active = true } }),
    categories = cms.db.categories.count({}), coupons = cms.db.coupons.count({}),
    recent_orders = recent, top_products = top_products, low_stock = low,
  })
end, { permission = P.stats })

cms.routes.get("/admin/settings", function(ctx) return ctx.json(config()) end, { permission = P.settings })

cms.routes.put("/admin/settings", function(ctx)
  local b = ctx.body or {}
  if b.store_name ~= nil then
    if type(b.store_name) ~= "string" or trim(b.store_name) == "" then return err(ctx, 400, "store_name must be non-empty") end
    cms.settings.set("shop.store_name", trim(b.store_name):sub(1, 120))
  end
  if b.currency ~= nil then
    local c = trim(b.currency):upper()
    if not c:match("^%u%u%u$") then return err(ctx, 400, "currency must be a 3-letter ISO code") end
    cms.settings.set("shop.currency", c)
  end
  if b.tax_rate ~= nil then
    local n = tonumber(b.tax_rate)
    if not n or n < 0 or n > 100 then return err(ctx, 400, "tax_rate must be 0-100") end
    cms.settings.set("shop.tax_rate", n)
  end
  for _, k in ipairs({ "shipping_flat", "free_shipping_over" }) do
    if b[k] ~= nil then
      local n = to_int(b[k])
      if not n or n < 0 then return err(ctx, 400, k .. " must be a non-negative integer (cents)") end
      cms.settings.set("shop." .. k, n)
    end
  end
  return ctx.json(config())
end, { permission = P.settings })

-- ------------------------------------------------------------------ admin UI registration

local function nav(label, path, icon, perm, order)
  cms.admin.register_navigation({ label = label, href = path, icon = icon, group = "Shop", permission = perm, order = order })
end
nav("Overview", "/shop", "layout-dashboard", P.stats, 1)
nav("Products", "/shop/products", "package", P.products, 2)
nav("Orders", "/shop/orders", "shopping-cart", P.orders, 3)
nav("Categories", "/shop/categories", "folder", P.categories, 4)
nav("Coupons", "/shop/coupons", "ticket", P.coupons, 5)

local function page(id, title, path, comp, icon, perm)
  cms.admin.register_page({ id = id, title = title, path = path, icon = icon, component = "shop:" .. comp, permission = perm })
  cms.ui.register_component({ id = comp, source = "src/admin/" .. comp .. ".svelte" })
end
page("shop_dashboard", "Shop overview", "/shop", "Dashboard", "layout-dashboard", P.stats)
page("shop_products", "Products", "/shop/products", "Products", "package", P.products)
page("shop_orders", "Orders", "/shop/orders", "Orders", "shopping-cart", P.orders)
page("shop_categories", "Categories", "/shop/categories", "Categories", "folder", P.categories)
page("shop_coupons", "Coupons", "/shop/coupons", "Coupons", "ticket", P.coupons)

cms.admin.register_widget({ id = "shop_overview", title = "Shop overview", component = "shop:Dashboard", permission = P.stats, size = "md" })

-- ------------------------------------------------------------------ jobs

cms.jobs.register({ id = "shop_low_stock", schedule = "0 6 * * *", handler = function()
  for _, p in ipairs(cms.db.products.find_many({ where = { stock = { lte = LOW_STOCK }, active = true }, limit = 100 })) do
    cms.events.emit("shop.stock.low", { slug = p.slug, title = p.title, stock = p.stock })
  end
end })

-- ------------------------------------------------------------------ seed

local function seed()
  local cat_defs = {
    { name = "Clothing", slug = "clothing", description = "Everyday essentials.", position = 1 },
    { name = "Home & Living", slug = "home-living", description = "Make your space yours.", position = 2 },
    { name = "Accessories", slug = "accessories", description = "Finishing touches.", position = 3 },
  }
  local cats = {}
  for _, c in ipairs(cat_defs) do
    local row = cms.db.categories.find_one({ where = { slug = c.slug } })
    if not row then
      c.image = "https://picsum.photos/seed/cat-" .. c.slug .. "/600/400"
      row = cms.db.categories.create(c)
    end
    cats[c.slug] = row
  end
  local products = {
    { "linen-shirt", "Linen Shirt", "clothing", 4900, 6900, "CL-001", 25, true, "Breathable linen shirt, relaxed fit." },
    { "classic-tee", "Classic Cotton Tee", "clothing", 1900, nil, "CL-002", 60, false, "Soft organic cotton t-shirt." },
    { "wool-hoodie", "Wool Blend Hoodie", "clothing", 8900, 10900, "CL-003", 12, true, "Warm, durable and made to last." },
    { "ceramic-mug", "Ceramic Mug", "home-living", 1500, nil, "HL-001", 80, false, "Hand-glazed 350ml stoneware mug." },
    { "scented-candle", "Scented Soy Candle", "home-living", 2400, 2900, "HL-002", 40, true, "Cedar and amber, 40 hour burn time." },
    { "throw-blanket", "Knit Throw Blanket", "home-living", 6500, nil, "HL-003", 3, false, "Chunky knit throw in natural wool." },
    { "leather-wallet", "Leather Wallet", "accessories", 5500, 6500, "AC-001", 30, true, "Full-grain leather bifold wallet." },
    { "canvas-tote", "Canvas Tote Bag", "accessories", 2200, nil, "AC-002", 50, false, "Heavy canvas tote with inner pocket." },
  }
  for _, d in ipairs(products) do
    if not cms.db.products.find_one({ where = { slug = d[1] } }) then
      cms.db.products.create({
        slug = d[1], title = d[2], category_id = cats[d[3]].id, price = d[4], compare_at_price = d[5] or 0,
        sku = d[6], stock = d[7], featured = d[8], active = true, description = d[9],
        images = cms.json.array({
          "https://picsum.photos/seed/" .. d[1] .. "/600/600",
          "https://picsum.photos/seed/" .. d[1] .. "-2/600/600",
        }),
      })
    end
  end
  if not cms.db.coupons.find_one({ where = { code = "WELCOME10" } }) then
    cms.db.coupons.create({ code = "WELCOME10", kind = "percent", value = 10, min_subtotal = 0, active = true })
  end
end

plugin.seed = seed

function plugin.activate()
  local ok, e = pcall(seed)
  if not ok then cms.log.error("shop seed failed: " .. tostring(e)) end
end
