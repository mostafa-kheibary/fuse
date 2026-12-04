// @fuse-cms/theme - runtime for Fuse themes. Works identically during SSR (in the
// worker) and in the browser (hydration).
//
// Svelte 5 SSR is synchronous, so data access is synchronous and backed by a
// request-scoped cache. When a page asks for data that is not in the cache,
// the miss is recorded and an empty value returned; the host (Rust) loads the
// missing queries, adds them to the cache and re-renders (max a few passes).
// The final cache is serialised into the page (#__CMS_DATA__) so the client
// hydrates with the exact same data.

const g = globalThis;

function readClientCtx() {
  if (typeof document === "undefined") return null;
  const el = document.getElementById("__CMS_DATA__");
  if (!el) return null;
  try {
    return JSON.parse(el.textContent || "{}");
  } catch {
    return null;
  }
}

function ctx() {
  if (!g.__CMS_CTX__) {
    g.__CMS_CTX__ = readClientCtx() || { fields: {}, data: {}, request: {}, site: {}, user: null };
  }
  return g.__CMS_CTX__;
}

function stable(v) {
  if (Array.isArray(v)) return "[" + v.map(stable).join(",") + "]";
  if (v && typeof v === "object") {
    return "{" + Object.keys(v).sort().filter((k) => v[k] !== undefined).map((k) => JSON.stringify(k) + ":" + stable(v[k])).join(",") + "}";
  }
  return JSON.stringify(v ?? null);
}

/** Cache key shared with the Rust side (see ssr.rs `DataQuery::key`). */
export function queryKey(op, type, opts) {
  return op + "|" + (type ?? "") + "|" + stable(opts ?? {});
}

function load(op, type, opts, fallback) {
  const c = ctx();
  const key = queryKey(op, type, opts);
  if (c.data && Object.prototype.hasOwnProperty.call(c.data, key)) return c.data[key];
  if (c.misses) {
    if (!c.misses.some((m) => m.key === key)) c.misses.push({ key, op, type: type ?? null, opts: opts ?? {} });
  }
  return fallback;
}

const content = {
  /** Array of content items. */
  list(type, opts = {}) {
    return load("list", type, opts, { items: [], total: 0 }).items;
  },
  /** { items, total, limit, offset } */
  query(type, opts = {}) {
    return load("list", type, opts, { items: [], total: 0, limit: opts.limit ?? 10, offset: opts.offset ?? 0 });
  },
  /** Single item by slug (null when missing). */
  get(type, slug) {
    return load("get", type, { slug }, null);
  },
  getBySlug(type, slug) {
    return content.get(type, slug);
  },
  search(q, opts = {}) {
    return load("search", null, { q, ...opts }, { items: [], total: 0 }).items;
  },
  categories() {
    return load("categories", null, {}, []);
  },
  tags() {
    return load("tags", null, {}, []);
  },
};

/** Editable field. `value` resolves from stored theme config, else default. */
function field(key, def = {}) {
  const c = ctx();
  const stored = c.fields ? c.fields[key] : undefined;
  const fallback = def.default !== undefined ? def.default : def.type === "repeater" ? [] : def.type === "boolean" ? false : "";
  return {
    key,
    type: def.type || "text",
    get value() {
      return stored !== undefined && stored !== null ? stored : fallback;
    },
  };
}

const response = {
  status(code) {
    ctx().response = { ...(ctx().response || {}), status: code };
  },
  redirect(location, code = 302) {
    ctx().response = { ...(ctx().response || {}), redirect: location, status: code };
  },
};

export const cms = {
  field,
  content,
  response,
  /** Generic data provider, e.g. plugin data: cms.data("shop.products", {limit: 3}) */
  data(name, params = {}) {
    return load("data", name, params, null);
  },
  site() {
    return ctx().site || {};
  },
  request() {
    return ctx().request || {};
  },
  user() {
    return ctx().user || null;
  },
};

export default cms;
