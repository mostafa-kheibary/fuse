//! Request-scoped data loading for themes (`cms.content.*`).
//!
//! `ContentSource` is the seam to cms-core's content API. `SqlContent` reads
//! the core `content` tables directly (published content only unless
//! `include_drafts`), flattening `data` JSON into each item so themes can use
//! `article.body`, `article.cover_image`, etc.
use std::collections::HashMap;
use std::sync::Arc;

use serde_json::{json, Map, Value};
use cms_core::db::{self, Pool};
use sqlx::Row as _;
use tokio::sync::RwLock;

use crate::ssr::DataQuery;

#[derive(Clone, Copy, Default)]
pub struct DataScope {
    pub include_drafts: bool,
}

/// Plugin-provided data: `cms.data("shop.products", {...})`.
#[async_trait::async_trait]
pub trait DataProvider: Send + Sync {
    async fn fetch(&self, params: Value) -> anyhow::Result<Value>;
}

#[derive(Clone, Default)]
pub struct Providers(Arc<RwLock<HashMap<String, Arc<dyn DataProvider>>>>);

impl Providers {
    pub async fn register(&self, name: &str, p: Arc<dyn DataProvider>) {
        self.0.write().await.insert(name.to_string(), p);
    }
    pub async fn get(&self, name: &str) -> Option<Arc<dyn DataProvider>> {
        self.0.read().await.get(name).cloned()
    }
}

fn sort_clause(sort: Option<&str>) -> String {
    let s = sort.unwrap_or("-published_at");
    let (col, dir) = match s.strip_prefix('-') {
        Some(c) => (c, "DESC"),
        None => (s, "ASC"),
    };
    let col = match col {
        "published_at" => "c.published_at",
        "created_at" => "c.created_at",
        "updated_at" => "c.updated_at",
        "title" => "c.title",
        "slug" => "c.slug",
        _ => "c.published_at",
    };
    format!("{col} {dir} NULLS LAST, c.created_at DESC")
}

const SELECT: &str = "SELECT c.id, c.content_type, c.slug, c.title, c.status, c.excerpt, c.data, c.seo,
        c.published_at, c.created_at, c.updated_at, u.display_name AS author
    FROM content c LEFT JOIN users u ON u.id = c.author_id";

/// Push a text bind and return its placeholder (`$n`).
fn bind(binds: &mut Vec<String>, v: impl Into<String>) -> String {
    binds.push(v.into());
    format!("${}", binds.len())
}

/// Condition for what the scope may see. Stored timestamps sort as text, so "already published" is a text compare.
fn visible(scope: DataScope, binds: &mut Vec<String>) -> String {
    if scope.include_drafts {
        "1=1".into()
    } else {
        format!("c.status = 'published' AND (c.published_at IS NULL OR c.published_at <= {})", bind(binds, db::now()))
    }
}

fn to_item(r: &db::Row) -> Value {
    let text = |col: &str| -> Option<String> { r.try_get::<Option<String>, _>(col).ok().flatten() };
    let s = |col: &str| -> Value { json!(text(col).unwrap_or_default()) };
    let opt = |col: &str| -> Value { text(col).map(Value::from).unwrap_or(Value::Null) };
    let mut m: Map<String, Value> = match text("data").map(|d| db::parse_json(&d)) {
        Some(Value::Object(o)) => o,
        _ => Map::new(),
    };
    m.insert("id".into(), s("id"));
    m.insert("type".into(), s("content_type"));
    m.insert("slug".into(), s("slug"));
    m.insert("title".into(), s("title"));
    m.insert("status".into(), s("status"));
    m.insert("excerpt".into(), s("excerpt"));
    m.insert("seo".into(), text("seo").map(|v| db::parse_json(&v)).unwrap_or(Value::Null));
    m.insert("author".into(), opt("author"));
    m.insert("published_at".into(), opt("published_at"));
    m.insert("created_at".into(), opt("created_at"));
    m.insert("updated_at".into(), opt("updated_at"));
    Value::Object(m)
}

pub async fn run_query(pool: &Pool, providers: &Providers, q: &DataQuery, scope: DataScope) -> anyhow::Result<Value> {
    let o = &q.opts;
    let ty = q.ty.as_deref().unwrap_or("");
    match q.op.as_str() {
        "list" => {
            let limit = o["limit"].as_i64().unwrap_or(10).clamp(1, 100);
            let offset = o["offset"].as_i64().unwrap_or(0).max(0);
            let mut binds = vec![];
            let mut where_sql = format!("c.content_type = {}", bind(&mut binds, ty));
            where_sql.push_str(&format!(" AND {}", visible(scope, &mut binds)));
            if let Some(category) = o["category"].as_str() {
                where_sql.push_str(&format!(
                    " AND EXISTS (SELECT 1 FROM content_categories cc JOIN categories ca ON ca.id = cc.category_id WHERE cc.content_id = c.id AND ca.slug = {})",
                    bind(&mut binds, category)
                ));
            }
            if let Some(tag) = o["tag"].as_str() {
                where_sql.push_str(&format!(
                    " AND EXISTS (SELECT 1 FROM content_tags ct JOIN tags t ON t.id = ct.tag_id WHERE ct.content_id = c.id AND t.slug = {})",
                    bind(&mut binds, tag)
                ));
            }
            let n = binds.len();
            let count_sql = format!("SELECT count(*) FROM content c WHERE {where_sql}");
            let mut count = sqlx::query_scalar(&count_sql);
            for b in &binds {
                count = count.bind(b);
            }
            let total: i64 = count.fetch_one(pool).await?;
            let sql = format!("{SELECT} WHERE {where_sql} ORDER BY {} LIMIT ${} OFFSET ${}", sort_clause(o["sort"].as_str()), n + 1, n + 2);
            let mut query = sqlx::query(&sql);
            for b in &binds {
                query = query.bind(b);
            }
            let rows = query.bind(limit).bind(offset).fetch_all(pool).await?;
            Ok(json!({"items": rows.iter().map(to_item).collect::<Vec<_>>(), "total": total, "limit": limit, "offset": offset}))
        }
        "get" => {
            let slug = o["slug"].as_str().unwrap_or("");
            let mut binds = vec![ty.to_string(), slug.to_string()];
            let sql = format!("{SELECT} WHERE c.content_type = $1 AND c.slug = $2 AND {}", visible(scope, &mut binds));
            let mut query = sqlx::query(&sql);
            for b in &binds {
                query = query.bind(b);
            }
            let row = query.fetch_optional(pool).await?;
            Ok(row.as_ref().map(to_item).unwrap_or(Value::Null))
        }
        "search" => {
            let text = o["q"].as_str().unwrap_or("");
            let limit = o["limit"].as_i64().unwrap_or(10).clamp(1, 100);
            if text.trim().is_empty() {
                return Ok(json!({"total": 0, "items": []}));
            }
            // Same matching as core content search: substring of title, excerpt or data, ignoring case.
            let mut binds = vec![db::like_contains(text)];
            let mut where_sql = format!("(lower(c.title) LIKE $1 OR lower(c.excerpt) LIKE $1 OR lower(c.data) LIKE $1) AND {}", visible(scope, &mut binds));
            if let Some(ty) = o["type"].as_str() {
                where_sql.push_str(&format!(" AND c.content_type = {}", bind(&mut binds, ty)));
            }
            // Title matches first, then newest.
            let sql = format!(
                "{SELECT} WHERE {where_sql}
                 ORDER BY CASE WHEN lower(c.title) LIKE $1 THEN 0 ELSE 1 END, COALESCE(c.published_at, c.created_at) DESC LIMIT ${}",
                binds.len() + 1
            );
            let mut query = sqlx::query(&sql);
            for b in &binds {
                query = query.bind(b);
            }
            let rows = query.bind(limit).fetch_all(pool).await?;
            let items: Vec<Value> = rows.iter().map(to_item).collect();
            Ok(json!({"total": items.len(), "items": items}))
        }
        "categories" | "tags" => {
            let sql = if q.op == "categories" { "SELECT slug, name FROM categories ORDER BY name" } else { "SELECT slug, name FROM tags ORDER BY name" };
            let rows = sqlx::query(sql).fetch_all(pool).await?;
            Ok(Value::Array(rows.iter().map(|r| json!({"slug": r.get::<String, _>("slug"), "name": r.get::<String, _>("name")})).collect()))
        }
        "data" => match providers.get(ty).await {
            Some(p) => p.fetch(o.clone()).await,
            // Built-in: `cms.data("plugin:<id>/<route>", params)` calls the plugin's public route
            // GET /api/p/<id>/<route>?params over loopback (anonymous, so only public routes).
            None => match ty.strip_prefix("plugin:") {
                Some(target) => plugin_route(target, o).await,
                None => Ok(Value::Null),
            },
        },
        other => anyhow::bail!("unknown data op {other}"),
    }
}

/// Site-wide settings exposed to themes as `cms.site()`; only `site.*` keys.
pub async fn site_settings(pool: &Pool) -> Value {
    cms_core::settings::all(pool, Some("site.")).await.unwrap_or(Value::Object(Map::new()))
}

static LOOPBACK: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// Set once by `ThemeManager::new` from `BIND_ADDR` (port only; always called via 127.0.0.1).
pub fn set_loopback_port(bind_addr: &str) {
    let port = bind_addr.rsplit(':').next().unwrap_or("3000");
    let _ = LOOPBACK.set(format!("http://127.0.0.1:{port}"));
}

async fn plugin_route(target: &str, params: &Value) -> anyhow::Result<Value> {
    let (id, route) = target.split_once('/').unwrap_or((target, ""));
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') || route.contains("..") {
        anyhow::bail!("invalid plugin data target {target:?}");
    }
    let base = LOOPBACK.get().cloned().unwrap_or_else(|| "http://127.0.0.1:3000".into());
    let query: Vec<(String, String)> = params
        .as_object()
        .map(|m| {
            m.iter()
                .filter_map(|(k, v)| match v {
                    Value::String(s) => Some((k.clone(), s.clone())),
                    Value::Number(n) => Some((k.clone(), n.to_string())),
                    Value::Bool(b) => Some((k.clone(), b.to_string())),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default();
    let resp = reqwest::Client::new()
        .get(format!("{base}/api/p/{id}/{route}"))
        .query(&query)
        .timeout(std::time::Duration::from_secs(5))
        .send()
        .await?;
    if !resp.status().is_success() {
        return Ok(Value::Null);
    }
    Ok(resp.json().await?)
}
