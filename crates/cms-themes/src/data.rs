//! Request-scoped data loading for themes (`cms.content.*`).
//!
//! `ContentSource` is the seam to cms-core's content API. `SqlContent` reads
//! the core `content` tables directly (published content only unless
//! `include_drafts`), flattening `data` JSON into each item so themes can use
//! `article.body`, `article.cover_image`, etc.
use std::collections::HashMap;
use std::sync::Arc;

use serde_json::{json, Map, Value};
use sqlx::{PgPool, Row};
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

const SELECT: &str = "SELECT c.id::text AS id, c.content_type, c.slug, c.title, c.status, c.excerpt, c.data, c.seo,
        c.published_at, c.created_at, c.updated_at, u.display_name AS author
    FROM content c LEFT JOIN users u ON u.id = c.author_id";

fn visible(scope: DataScope) -> &'static str {
    if scope.include_drafts {
        "TRUE"
    } else {
        "c.status = 'published' AND (c.published_at IS NULL OR c.published_at <= now())"
    }
}

fn to_item(r: &sqlx::postgres::PgRow) -> Value {
    let mut m: Map<String, Value> = match r.try_get::<Value, _>("data") {
        Ok(Value::Object(o)) => o,
        _ => Map::new(),
    };
    let ts = |col: &str| -> Value {
        r.try_get::<Option<chrono::DateTime<chrono::Utc>>, _>(col).ok().flatten().map(|d| json!(d.to_rfc3339())).unwrap_or(Value::Null)
    };
    let s = |col: &str| -> Value { json!(r.try_get::<Option<String>, _>(col).ok().flatten().unwrap_or_default()) };
    m.insert("id".into(), s("id"));
    m.insert("type".into(), s("content_type"));
    m.insert("slug".into(), s("slug"));
    m.insert("title".into(), s("title"));
    m.insert("status".into(), s("status"));
    m.insert("excerpt".into(), s("excerpt"));
    m.insert("seo".into(), r.try_get::<Value, _>("seo").unwrap_or(Value::Null));
    m.insert("author".into(), r.try_get::<Option<String>, _>("author").ok().flatten().map(Value::from).unwrap_or(Value::Null));
    m.insert("published_at".into(), ts("published_at"));
    m.insert("created_at".into(), ts("created_at"));
    m.insert("updated_at".into(), ts("updated_at"));
    Value::Object(m)
}

pub async fn run_query(pool: &PgPool, providers: &Providers, q: &DataQuery, scope: DataScope) -> anyhow::Result<Value> {
    let o = &q.opts;
    let ty = q.ty.as_deref().unwrap_or("");
    match q.op.as_str() {
        "list" => {
            let limit = o["limit"].as_i64().unwrap_or(10).clamp(1, 100);
            let offset = o["offset"].as_i64().unwrap_or(0).max(0);
            let category = o["category"].as_str();
            let tag = o["tag"].as_str();
            let where_sql = format!(
                "c.content_type = $1 AND {} AND ($2::text IS NULL OR EXISTS (SELECT 1 FROM content_categories cc JOIN categories ca ON ca.id = cc.category_id WHERE cc.content_id = c.id AND ca.slug = $2))
                 AND ($3::text IS NULL OR EXISTS (SELECT 1 FROM content_tags ct JOIN tags t ON t.id = ct.tag_id WHERE ct.content_id = c.id AND t.slug = $3))",
                visible(scope)
            );
            let total: i64 = sqlx::query_scalar(&format!("SELECT count(*) FROM content c WHERE {where_sql}"))
                .bind(ty).bind(category).bind(tag).fetch_one(pool).await?;
            let rows = sqlx::query(&format!("{SELECT} WHERE {where_sql} ORDER BY {} LIMIT $4 OFFSET $5", sort_clause(o["sort"].as_str())))
                .bind(ty).bind(category).bind(tag).bind(limit).bind(offset).fetch_all(pool).await?;
            Ok(json!({"items": rows.iter().map(to_item).collect::<Vec<_>>(), "total": total, "limit": limit, "offset": offset}))
        }
        "get" => {
            let slug = o["slug"].as_str().unwrap_or("");
            let row = sqlx::query(&format!("{SELECT} WHERE c.content_type = $1 AND c.slug = $2 AND {}", visible(scope)))
                .bind(ty).bind(slug).fetch_optional(pool).await?;
            Ok(row.as_ref().map(to_item).unwrap_or(Value::Null))
        }
        "search" => {
            let text = o["q"].as_str().unwrap_or("");
            let limit = o["limit"].as_i64().unwrap_or(10).clamp(1, 100);
            let rows = sqlx::query(&format!(
                "{SELECT} WHERE {} AND c.search @@ plainto_tsquery('simple', $1) AND ($2::text IS NULL OR c.content_type = $2)
                 ORDER BY ts_rank(c.search, plainto_tsquery('simple', $1)) DESC LIMIT $3",
                visible(scope)
            ))
            .bind(text).bind(o["type"].as_str()).bind(limit).fetch_all(pool).await?;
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
pub async fn site_settings(pool: &PgPool) -> Value {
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
