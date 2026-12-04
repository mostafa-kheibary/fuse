CREATE TABLE IF NOT EXISTS plugin_shop_products (
  id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  slug text NOT NULL UNIQUE,
  title text NOT NULL,
  description text,
  price integer NOT NULL DEFAULT 0,
  compare_at_price integer,
  sku text,
  stock integer NOT NULL DEFAULT 0,
  images jsonb NOT NULL DEFAULT '[]'::jsonb,
  category_id text NOT NULL DEFAULT '',
  featured boolean NOT NULL DEFAULT false,
  active boolean NOT NULL DEFAULT true,
  created_at timestamptz NOT NULL DEFAULT now(),
  updated_at timestamptz DEFAULT now()
);
CREATE INDEX IF NOT EXISTS plugin_shop_products_category_idx ON plugin_shop_products (category_id);
CREATE INDEX IF NOT EXISTS plugin_shop_products_active_idx ON plugin_shop_products (active, featured);
