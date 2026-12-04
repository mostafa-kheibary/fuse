# Shop plugin (`shop`)

E-commerce for Fuse CMS: categories, products, coupons, orders (pay on delivery / manual payment), stock,
admin UI and a public JSON API for storefront themes. All money is **integer minor units (cents)**.
Prices are never trusted from the client: carts and checkout are priced server-side from the database only.

## Install
```bash
cargo build -p cms-cli
./target/debug/cms plugin validate shop
./target/debug/cms plugin test shop
# activate from the admin (Plugins) or: cms plugin activate shop
```
Activation applies migrations `plugin_shop_*`, registers permissions (granted to `administrator`), settings,
admin pages and **seeds demo data once** (3 categories, 8 products, coupon `WELCOME10`; idempotent by slug/code).

## Public API (no auth) - base `/api/p/shop`
Errors are `{ "error": { "code": "plugin_error", "message": "..." } }` (checkout 409 additionally returns top-level `{ "error": "msg", "issues": [...] }`) with an HTTP status (400 validation, 404, 409 stock conflict, 422 coupon).
Empty lists are always `[]`. Timestamps are ISO strings.

### Objects
```jsonc
// Product
{ "id":"uuid", "slug":"linen-shirt", "title":"...", "description":"...", "price":4900,
  "compare_at_price":6900 /* or null */, "sku":"SH-001", "stock":12, "in_stock":true,
  "images":["https://..."], "category_id":"uuid|null",
  "category": { "id":"uuid", "slug":"clothing", "name":"Clothing" } /* or null */,
  "featured":true, "created_at":"..." }
// Category
{ "id","slug","name","description","image","position","product_count" }
```

### `GET /config`
`{ "store_name":"Fuse Shop", "currency":"USD", "tax_rate":8.5, "shipping_flat":500, "free_shipping_over":5000 }`
(`tax_rate` is a percent; `free_shipping_over` 0 = disabled; `shipping_flat`/`free_shipping_over` in cents.)

### `GET /products`
Query: `q` (title contains, case-insensitive), `category` (category **slug**), `featured` (`1|true`),
`sort` (`newest` default | `price_asc` | `price_desc` | `title`), `limit` (default 24, max 100), `offset`.
Only `active` products. Response: `{ "items":[Product], "total":123, "limit":24, "offset":0 }`.

### `GET /products/:slug`
Product (404 if missing or inactive). Includes `related`: up to 4 other products of the same category.

### `GET /categories`
`[Category]` ordered by `position`, then name (`product_count` counts active products).

### `POST /cart/quote`
Body: `{ "items":[{ "product_id":"uuid" | "slug":"x", "qty":2 }], "coupon":"WELCOME10" }` (coupon optional;
max 50 lines, qty 1..99; duplicate lines are merged). Always 200 for a well-formed body:
```jsonc
{ "currency":"USD",
  "lines":[{ "product_id","slug","title","image","unit_price":4900,"qty":2,"line_total":9800,
             "available":12, "ok":true, "issue":null /* e.g. "Only 1 left" | "Unavailable" */ }],
  "subtotal":9800, "discount":980, "shipping":0, "tax":751, "total":9571,
  "coupon": { "code":"WELCOME10", "valid":true, "message":null, "discount":980 } /* null if none sent */,
  "ok":true /* false if any line has an issue */, "issues":["..."] }
```
Unknown/inactive products show up as lines with `ok:false` and `issue`. Invalid coupon -> `valid:false`, `message`, discount 0.
Formula: `discount` from coupon (percent of subtotal or fixed, capped at subtotal);
`shipping = 0` if cart empty or `subtotal-discount >= free_shipping_over` (when > 0) else `shipping_flat`;
`tax = round((subtotal-discount) * tax_rate/100)`; `total = subtotal - discount + shipping + tax`.

### `POST /orders` (checkout, pay on delivery)
Body:
```jsonc
{ "items":[{ "product_id|slug", "qty" }], "coupon":"CODE",
  "email":"a@b.com", "name":"Jane Doe", "notes":"optional",
  "address": { "line1":"...", "line2":"", "city":"...", "state":"", "postal_code":"...", "country":"US", "phone":"" } }
```
Required: `email`, `name`, `address.line1`, `address.city`, `items` (non-empty). Re-validates everything server-side
(active products, stock, prices, coupon), decrements stock, increments coupon usage, emits `shop.order.created`.
Success `201`:
```json
{ "order": { "number":"SH-483920", "status":"pending", "email":"a@b.com", "currency":"USD",
             "subtotal":9800, "discount":980, "shipping":0, "tax":751, "total":9571, "created_at":"..." },
  "number":"SH-483920", "total":9571, "currency":"USD", "status":"pending" }
```
`409` with `{ "error":"...", "issues":[...] }` if stock changed/unavailable, `422` for an invalid coupon, `400` for bad input.

### `GET /orders/:number?email=a@b.com`
Requires the matching email (case-insensitive) else `404`. Returns
`{ number,status,email,name,address,notes,subtotal,discount,shipping,tax,total,coupon_code,currency,created_at,
   items:[{ product_id,slug,title,price,qty,line_total }] }`. Status: `pending|paid|shipped|cancelled`.

## Admin API (cookie/bearer auth + permission) - base `/api/p/shop/admin`
| Route | Permission |
|---|---|
| `GET/POST /products`, `GET/PUT/DELETE /products/:id` | `shop.products.manage` |
| `GET/POST /categories`, `GET/PUT/DELETE /categories/:id` | `shop.categories.manage` |
| `GET/POST /coupons`, `GET/PUT/DELETE /coupons/:id` | `shop.coupons.manage` |
| `GET /orders` (`status`, `q`, `limit`, `offset`), `GET /orders/:id` (id or number), `PUT /orders/:id/status` `{status}` | `shop.orders.manage` |
| `GET /stats` | `shop.stats.view` |
| `GET/PUT /settings` | `shop.settings.manage` |

Lists return `{items,total}`. Cancelling an order restocks its items (cancelled is terminal).
Product body: `title, slug?, description, price, compare_at_price, sku, stock, images[], category_id, featured, active`.
Category: `name, slug?, description, image, position`. Coupon: `code, kind ("percent"|"fixed"), value, active, min_subtotal, max_uses`.

## Settings (`shop.*`)
`shop.store_name`, `shop.currency` (ISO code), `shop.tax_rate` (percent), `shop.shipping_flat` (cents), `shop.free_shipping_over` (cents).

## Permissions
`shop.products.manage`, `shop.categories.manage`, `shop.coupons.manage`, `shop.orders.manage`, `shop.stats.view`,
`shop.settings.manage` - all granted to `administrator`.

## Events
`shop.order.created {number,email,total,items}`, `shop.order.status_changed {number,from,to}`, `shop.stock.low {slug,title,stock}`
(daily job `shop_low_stock`, threshold 5).

## Admin UI
Nav group "Shop": Dashboard, Products, Orders, Categories, Coupons (`assets/admin/*.js`, plain ES modules, mount contract
`export default function mount(el,{api}) -> {destroy}`; Svelte sources in `src/admin/`). Dashboard widget `shop:Dashboard`.

## Limitations
The Lua API has no transactions/atomic SQL, so stock decrement is read-check-write with a post-check and rollback;
extremely concurrent checkouts of the last unit are best-effort. Orders reference products by snapshot only.
Payments are manual ("pay on delivery"); mark orders `paid` in the admin.
