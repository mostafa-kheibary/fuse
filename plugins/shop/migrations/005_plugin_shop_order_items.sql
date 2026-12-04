CREATE TABLE IF NOT EXISTS plugin_shop_order_items (
  id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  order_id uuid NOT NULL,
  product_id uuid,
  slug text,
  title text NOT NULL,
  price integer NOT NULL DEFAULT 0,
  qty integer NOT NULL DEFAULT 1,
  line_total integer NOT NULL DEFAULT 0,
  created_at timestamptz NOT NULL DEFAULT now(),
  updated_at timestamptz DEFAULT now()
);
CREATE INDEX IF NOT EXISTS plugin_shop_order_items_order_idx ON plugin_shop_order_items (order_id);
