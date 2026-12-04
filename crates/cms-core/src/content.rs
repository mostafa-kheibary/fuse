//! Content engine: content types, content CRUD, revisions, taxonomy links, relationships, search,
//! scheduled publishing. All read functions return JSON (`serde_json::Value`) so themes/plugins
//! can use them directly.
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::Row as _;
use uuid::Uuid;

use crate::db::{self, Pool, Tx};
use crate::util::slugify;
use crate::{AppState, Error, Result};

const SELECT: &str = "SELECT c.id, c.content_type, c.slug, c.title, c.status, c.excerpt, c.data, c.seo, c.author_id,
    u.display_name AS author_name, c.publish_at, c.published_at, c.created_at, c.updated_at
  FROM content c LEFT JOIN users u ON u.id = c.author_id";

/// Query filters for [`list`] / [`count`].
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Filters {
    /// `None` => published only. `Some("any")` => no status filter.
    pub status: Option<String>,
    /// category slug
    pub category: Option<String>,
    /// tag slug
    pub tag: Option<String>,
    /// text query: matches title, excerpt and data, ignoring case
    pub search: Option<String>,
    pub author_id: Option<Uuid>,
    /// newest (default) | oldest | title | updated | relevance
    pub order: Option<String>,
}

/// WHERE clause for the filters and its bound values (all text), in placeholder order.
fn where_clause(content_type: &str, f: &Filters) -> (String, Vec<String>) {
    let mut sql = String::from(" WHERE c.content_type = $1");
    let mut binds = vec![content_type.to_string()];
    let status = f.status.as_deref().unwrap_or("published");
    if status != "any" {
        binds.push(status.to_string());
        sql.push_str(&format!(" AND c.status = ${}", binds.len()));
    }
    if let Some(slug) = &f.category {
        binds.push(slug.clone());
        sql.push_str(&format!(
            " AND EXISTS (SELECT 1 FROM content_categories cc JOIN categories k ON k.id=cc.category_id WHERE cc.content_id=c.id AND k.slug=${})",
            binds.len()
        ));
    }
    if let Some(slug) = &f.tag {
        binds.push(slug.clone());
        sql.push_str(&format!(
            " AND EXISTS (SELECT 1 FROM content_tags ct JOIN tags t ON t.id=ct.tag_id WHERE ct.content_id=c.id AND t.slug=${})",
            binds.len()
        ));
    }
    if let Some(q) = f.search.as_deref().filter(|q| !q.trim().is_empty()) {
        binds.push(db::like_contains(q));
        let n = binds.len();
        sql.push_str(&format!(" AND (lower(c.title) LIKE ${n} OR lower(c.excerpt) LIKE ${n} OR lower(c.data) LIKE ${n})"));
    }
    if let Some(author) = f.author_id {
        binds.push(author.to_string());
        sql.push_str(&format!(" AND c.author_id = ${}", binds.len()));
    }
    (sql, binds)
}

/// ORDER BY expression. `title_match` is a placeholder number bound to the title pattern (relevance).
fn order_clause(f: &Filters, title_match: Option<usize>) -> String {
    match (f.order.as_deref(), title_match) {
        (Some("oldest"), _) => "COALESCE(c.published_at, c.created_at) ASC".into(),
        (Some("title"), _) => "c.title ASC".into(),
        (Some("updated"), _) => "c.updated_at DESC".into(),
        // Title matches first, then newest.
        (Some("relevance"), Some(n)) => {
            format!("CASE WHEN lower(c.title) LIKE ${n} THEN 0 ELSE 1 END, COALESCE(c.published_at, c.created_at) DESC")
        }
        _ => "COALESCE(c.published_at, c.created_at) DESC".into(),
    }
}

/// Content rows as JSON, each with its `categories` and `tags` (`[{id, slug, name}]`, by name).
async fn to_json(pool: &Pool, rows: &[db::Row]) -> Result<Vec<Value>> {
    let mut items = db::rows_to_json(rows, &["data", "seo"], &[]);
    if items.is_empty() {
        return Ok(items);
    }
    let ids: Vec<String> = items.iter().map(|v| v["id"].as_str().unwrap_or_default().to_string()).collect();
    let marks = db::placeholders(1, ids.len());
    for (key, sql) in [
        ("categories", format!("SELECT l.content_id, t.id, t.slug, t.name FROM content_categories l JOIN categories t ON t.id = l.category_id WHERE l.content_id IN ({marks}) ORDER BY t.name")),
        ("tags", format!("SELECT l.content_id, t.id, t.slug, t.name FROM content_tags l JOIN tags t ON t.id = l.tag_id WHERE l.content_id IN ({marks}) ORDER BY t.name")),
    ] {
        let mut q = sqlx::query(&sql);
        for id in &ids {
            q = q.bind(id);
        }
        let mut by_content: std::collections::HashMap<String, Vec<Value>> = Default::default();
        for r in q.fetch_all(pool).await? {
            let content_id: String = r.try_get(0)?;
            let (id, slug, name): (String, String, String) = (r.try_get(1)?, r.try_get(2)?, r.try_get(3)?);
            by_content.entry(content_id).or_default().push(json!({"id": id, "slug": slug, "name": name}));
        }
        for (item, id) in items.iter_mut().zip(&ids) {
            item[key] = Value::Array(by_content.remove(id).unwrap_or_default());
        }
    }
    Ok(items)
}

async fn one(pool: &Pool, row: Option<db::Row>) -> Result<Option<Value>> {
    match row {
        Some(r) => Ok(to_json(pool, &[r]).await?.pop()),
        None => Ok(None),
    }
}

/// List content of a type as a JSON array.
pub async fn list(pool: &Pool, content_type: &str, filters: &Filters, limit: i64, offset: i64) -> Result<Value> {
    let (wh, binds) = where_clause(content_type, filters);
    let searching = filters.search.as_deref().is_some_and(|q| !q.trim().is_empty());
    // The search pattern is the last text bind unless an author filter follows it.
    let title_match = searching.then(|| binds.len() - filters.author_id.is_some() as usize);
    let n = binds.len();
    let sql = format!("{SELECT}{wh} ORDER BY {} LIMIT ${} OFFSET ${}", order_clause(filters, title_match), n + 1, n + 2);
    let mut q = sqlx::query(&sql);
    for b in &binds {
        q = q.bind(b);
    }
    let rows = q.bind(limit.clamp(1, 500)).bind(offset.max(0)).fetch_all(pool).await?;
    Ok(Value::Array(to_json(pool, &rows).await?))
}

/// Count matching content (for pagination).
pub async fn count(pool: &Pool, content_type: &str, filters: &Filters) -> Result<i64> {
    let (wh, binds) = where_clause(content_type, filters);
    let sql = format!("SELECT count(*) FROM content c{wh}");
    let mut q = sqlx::query_as(&sql);
    for b in &binds {
        q = q.bind(b);
    }
    let (n,): (i64,) = q.fetch_one(pool).await?;
    Ok(n)
}

/// Published content by slug (None if missing / not published).
pub async fn get_by_slug(pool: &Pool, content_type: &str, slug: &str) -> Result<Option<Value>> {
    let sql = format!("{SELECT} WHERE c.content_type=$1 AND c.slug=$2 AND c.status='published'");
    let r = sqlx::query(&sql).bind(content_type).bind(slug).fetch_optional(pool).await?;
    one(pool, r).await
}

/// Any-status lookup by slug (admin use).
pub async fn get_by_slug_any(pool: &Pool, content_type: &str, slug: &str) -> Result<Option<Value>> {
    let sql = format!("{SELECT} WHERE c.content_type=$1 AND c.slug=$2");
    let r = sqlx::query(&sql).bind(content_type).bind(slug).fetch_optional(pool).await?;
    one(pool, r).await
}

pub async fn get(pool: &Pool, id: Uuid) -> Result<Option<Value>> {
    let sql = format!("{SELECT} WHERE c.id=$1");
    let r = sqlx::query(&sql).bind(id.to_string()).fetch_optional(pool).await?;
    one(pool, r).await
}

// ---------------------------------------------------------------- content types

pub async fn list_types(pool: &Pool) -> Result<Vec<Value>> {
    let rows = sqlx::query("SELECT name, label, fields, plugin_id FROM content_types ORDER BY name").fetch_all(pool).await?;
    Ok(db::rows_to_json(&rows, &["fields"], &[]))
}

/// Upsert a content type (used by the REST API and by plugins).
pub async fn register_type(pool: &Pool, name: &str, label: &str, fields: &Value, plugin_id: Option<&str>) -> Result<()> {
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-') {
        return Err(Error::BadRequest("content type name must be lowercase [a-z0-9_-]".into()));
    }
    if !fields.is_array() {
        return Err(Error::BadRequest("fields must be an array".into()));
    }
    sqlx::query(
        "INSERT INTO content_types (name, label, fields, plugin_id, created_at, updated_at) VALUES ($1,$2,$3,$4,$5,$5)
         ON CONFLICT (name) DO UPDATE SET label=EXCLUDED.label, fields=EXCLUDED.fields,
           plugin_id=COALESCE(EXCLUDED.plugin_id, content_types.plugin_id), updated_at=EXCLUDED.updated_at",
    )
    .bind(name)
    .bind(label)
    .bind(db::json(fields))
    .bind(plugin_id)
    .bind(db::now())
    .execute(pool)
    .await?;
    Ok(())
}

async fn type_fields(pool: &Pool, name: &str) -> Result<Value> {
    let r: Option<(String,)> = sqlx::query_as("SELECT fields FROM content_types WHERE name=$1")
        .bind(name)
        .fetch_optional(pool)
        .await?;
    r.map(|r| db::parse_json(&r.0)).ok_or_else(|| Error::BadRequest(format!("unknown content type '{name}'")))
}

/// Check required fields declared on the content type. `title` maps to the title column.
pub fn validate_required(fields: &Value, title: &str, data: &Value) -> Result<()> {
    for f in fields.as_array().into_iter().flatten() {
        if f.get("required").and_then(Value::as_bool) != Some(true) {
            continue;
        }
        let name = f.get("name").and_then(Value::as_str).unwrap_or("");
        let missing = if name == "title" {
            title.trim().is_empty()
        } else {
            match data.get(name) {
                None | Some(Value::Null) => true,
                Some(Value::String(s)) => s.trim().is_empty(),
                _ => false,
            }
        };
        if missing {
            return Err(Error::BadRequest(format!("field '{name}' is required")));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- create / update

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ContentInput {
    pub content_type: String,
    pub title: String,
    pub slug: Option<String>,
    /// draft (default) | scheduled | published | archived
    pub status: Option<String>,
    pub excerpt: Option<String>,
    pub data: Option<Value>,
    pub seo: Option<Value>,
    pub publish_at: Option<DateTime<Utc>>,
    pub category_ids: Option<Vec<Uuid>>,
    /// tag names; created on demand
    pub tags: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ContentPatch {
    pub title: Option<String>,
    pub slug: Option<String>,
    pub status: Option<String>,
    pub excerpt: Option<String>,
    pub data: Option<Value>,
    pub seo: Option<Value>,
    pub publish_at: Option<DateTime<Utc>>,
    pub category_ids: Option<Vec<Uuid>>,
    pub tags: Option<Vec<String>>,
}

fn check_status(s: &str) -> Result<()> {
    match s {
        "draft" | "scheduled" | "published" | "archived" => Ok(()),
        _ => Err(Error::BadRequest(format!("invalid status '{s}'"))),
    }
}

async fn unique_slug(tx: &mut Tx<'_>, ctype: &str, base: &str, except: Option<Uuid>) -> Result<String> {
    let except = except.map(|id| id.to_string()).unwrap_or_default();
    let mut candidate = base.to_string();
    let mut n = 1;
    loop {
        let (taken,): (i64,) = sqlx::query_as("SELECT count(*) FROM content WHERE content_type=$1 AND slug=$2 AND id <> $3")
            .bind(ctype)
            .bind(&candidate)
            .bind(&except)
            .fetch_one(&mut **tx)
            .await?;
        if taken == 0 {
            return Ok(candidate);
        }
        n += 1;
        candidate = format!("{base}-{n}");
    }
}

async fn set_links(tx: &mut Tx<'_>, id: Uuid, cats: &Option<Vec<Uuid>>, tags: &Option<Vec<String>>) -> Result<()> {
    let id = id.to_string();
    if let Some(cats) = cats {
        sqlx::query("DELETE FROM content_categories WHERE content_id=$1").bind(&id).execute(&mut **tx).await?;
        for c in cats {
            sqlx::query("INSERT INTO content_categories (content_id, category_id) VALUES ($1,$2) ON CONFLICT DO NOTHING")
                .bind(&id)
                .bind(c.to_string())
                .execute(&mut **tx)
                .await?;
        }
    }
    if let Some(tags) = tags {
        sqlx::query("DELETE FROM content_tags WHERE content_id=$1").bind(&id).execute(&mut **tx).await?;
        for name in tags.iter().map(|t| t.trim()).filter(|t| !t.is_empty()) {
            let (tag_id,): (String,) = sqlx::query_as(
                "INSERT INTO tags (id, slug, name, created_at) VALUES ($1,$2,$3,$4)
                 ON CONFLICT (slug) DO UPDATE SET slug=EXCLUDED.slug RETURNING id",
            )
            .bind(db::new_id())
            .bind(slugify(name))
            .bind(name)
            .bind(db::now())
            .fetch_one(&mut **tx)
            .await?;
            sqlx::query("INSERT INTO content_tags (content_id, tag_id) VALUES ($1,$2) ON CONFLICT DO NOTHING")
                .bind(&id)
                .bind(tag_id)
                .execute(&mut **tx)
                .await?;
        }
    }
    Ok(())
}

async fn snapshot(tx: &mut Tx<'_>, id: Uuid, author: Option<Uuid>) -> Result<()> {
    let row = sqlx::query("SELECT title, slug, status, excerpt, data, seo, publish_at FROM content WHERE id=$1")
        .bind(id.to_string())
        .fetch_one(&mut **tx)
        .await?;
    let snap = db::row_to_json(&row, &["data", "seo"], &[]);
    sqlx::query(
        "INSERT INTO content_revisions (id, content_id, revision, snapshot, author_id, created_at)
         VALUES ($1, $2, COALESCE((SELECT max(revision) FROM content_revisions WHERE content_id=$2),0)+1, $3, $4, $5)",
    )
    .bind(db::new_id())
    .bind(id.to_string())
    .bind(db::json(&snap))
    .bind(author.map(|a| a.to_string()))
    .bind(db::now())
    .execute(&mut **tx)
    .await?;
    Ok(())
}

fn status_event(status: &str) -> &'static str {
    if status == "published" { "content.published" } else { "content.updated" }
}

pub async fn create(state: &AppState, input: ContentInput, author: Option<Uuid>) -> Result<Value> {
    let status = input.status.clone().unwrap_or_else(|| "draft".into());
    check_status(&status)?;
    let data = input.data.clone().unwrap_or_else(|| json!({}));
    if !data.is_object() {
        return Err(Error::BadRequest("data must be an object".into()));
    }
    if status != "draft" {
        validate_required(&type_fields(&state.pool, &input.content_type).await?, &input.title, &data)?;
    } else {
        type_fields(&state.pool, &input.content_type).await?;
    }
    if status == "scheduled" && input.publish_at.is_none() {
        return Err(Error::BadRequest("publish_at required for scheduled content".into()));
    }
    if input.title.trim().is_empty() {
        return Err(Error::BadRequest("title required".into()));
    }
    let mut tx = db::begin(&state.pool).await?;
    let base = slugify(input.slug.as_deref().filter(|s| !s.is_empty()).unwrap_or(&input.title));
    let slug = unique_slug(&mut tx, &input.content_type, &base, None).await?;
    let id = Uuid::new_v4();
    let now = db::now();
    sqlx::query(
        "INSERT INTO content (id, content_type, slug, title, status, excerpt, data, seo, author_id, publish_at, published_at, created_at, updated_at)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$12)",
    )
    .bind(id.to_string())
    .bind(&input.content_type)
    .bind(&slug)
    .bind(&input.title)
    .bind(&status)
    .bind(input.excerpt.clone().unwrap_or_default())
    .bind(db::json(&data))
    .bind(db::json(&input.seo.clone().unwrap_or_else(|| json!({}))))
    .bind(author.map(|a| a.to_string()))
    .bind(input.publish_at.map(db::ts))
    .bind((status == "published").then(|| now.clone()))
    .bind(&now)
    .execute(&mut *tx)
    .await?;
    set_links(&mut tx, id, &input.category_ids, &input.tags).await?;
    snapshot(&mut tx, id, author).await?;
    tx.commit().await?;
    let out = get(&state.pool, id).await?.ok_or_else(|| Error::NotFound("content".into()))?;
    state.events.emit("content.created", out.clone());
    if status == "published" {
        state.events.emit("content.published", out.clone());
    }
    Ok(out)
}

pub async fn update(state: &AppState, id: Uuid, p: ContentPatch, author: Option<Uuid>) -> Result<Value> {
    let current = get(&state.pool, id).await?.ok_or_else(|| Error::NotFound("content".into()))?;
    let ctype = current["content_type"].as_str().unwrap_or_default().to_string();
    let old_status = current["status"].as_str().unwrap_or("draft").to_string();
    let status = p.status.clone().unwrap_or_else(|| old_status.clone());
    check_status(&status)?;
    let title = p.title.clone().unwrap_or_else(|| current["title"].as_str().unwrap_or("").to_string());
    let data = p.data.clone().unwrap_or_else(|| current["data"].clone());
    if !data.is_object() {
        return Err(Error::BadRequest("data must be an object".into()));
    }
    if status != "draft" {
        validate_required(&type_fields(&state.pool, &ctype).await?, &title, &data)?;
    }
    let publish_at = p.publish_at.or_else(|| {
        current["publish_at"].as_str().and_then(|s| s.parse::<DateTime<Utc>>().ok())
    });
    if status == "scheduled" && publish_at.is_none() {
        return Err(Error::BadRequest("publish_at required for scheduled content".into()));
    }
    let mut tx = db::begin(&state.pool).await?;
    let slug = match p.slug.as_deref().filter(|s| !s.is_empty()) {
        Some(s) => unique_slug(&mut tx, &ctype, &slugify(s), Some(id)).await?,
        None => current["slug"].as_str().unwrap_or_default().to_string(),
    };
    sqlx::query(
        "UPDATE content SET title=$2, slug=$3, status=$4, excerpt=$5, data=$6, seo=$7, publish_at=$8,
           published_at = CASE WHEN $4='published' AND published_at IS NULL THEN $9
                               WHEN $4 IN ('draft','scheduled') THEN NULL ELSE published_at END,
           updated_at=$9 WHERE id=$1",
    )
    .bind(id.to_string())
    .bind(&title)
    .bind(&slug)
    .bind(&status)
    .bind(p.excerpt.clone().unwrap_or_else(|| current["excerpt"].as_str().unwrap_or("").to_string()))
    .bind(db::json(&data))
    .bind(db::json(&p.seo.clone().unwrap_or_else(|| current["seo"].clone())))
    .bind(publish_at.map(db::ts))
    .bind(db::now())
    .execute(&mut *tx)
    .await?;
    set_links(&mut tx, id, &p.category_ids, &p.tags).await?;
    snapshot(&mut tx, id, author).await?;
    tx.commit().await?;
    let out = get(&state.pool, id).await?.ok_or_else(|| Error::NotFound("content".into()))?;
    state.events.emit("content.updated", out.clone());
    if status == "published" && old_status != "published" {
        state.events.emit(status_event(&status), out.clone());
    }
    Ok(out)
}

pub async fn set_status(state: &AppState, id: Uuid, status: &str, author: Option<Uuid>) -> Result<Value> {
    update(state, id, ContentPatch { status: Some(status.to_string()), ..Default::default() }, author).await
}

pub async fn delete(state: &AppState, id: Uuid) -> Result<()> {
    let existing = get(&state.pool, id).await?.ok_or_else(|| Error::NotFound("content".into()))?;
    sqlx::query("DELETE FROM content WHERE id=$1").bind(id.to_string()).execute(&state.pool).await?;
    state.events.emit("content.deleted", existing);
    Ok(())
}

// ---------------------------------------------------------------- revisions

pub async fn revisions(pool: &Pool, id: Uuid) -> Result<Vec<Value>> {
    let rows = sqlx::query(
        "SELECT revision, snapshot, author_id, created_at FROM content_revisions WHERE content_id=$1 ORDER BY revision DESC",
    )
    .bind(id.to_string())
    .fetch_all(pool)
    .await?;
    Ok(db::rows_to_json(&rows, &["snapshot"], &[]))
}

pub async fn restore_revision(state: &AppState, id: Uuid, revision: i32, author: Option<Uuid>) -> Result<Value> {
    let r: Option<(String,)> = sqlx::query_as("SELECT snapshot FROM content_revisions WHERE content_id=$1 AND revision=$2")
        .bind(id.to_string())
        .bind(revision as i64)
        .fetch_optional(&state.pool)
        .await?;
    let s = db::parse_json(&r.ok_or_else(|| Error::NotFound("revision".into()))?.0);
    let patch = ContentPatch {
        title: s["title"].as_str().map(String::from),
        slug: s["slug"].as_str().map(String::from),
        status: Some("draft".into()),
        excerpt: s["excerpt"].as_str().map(String::from),
        data: Some(s["data"].clone()),
        seo: Some(s["seo"].clone()),
        ..Default::default()
    };
    update(state, id, patch, author).await
}

// ---------------------------------------------------------------- relationships

#[derive(Debug, Deserialize)]
pub struct RelationInput {
    pub to_id: Uuid,
    pub kind: Option<String>,
}

/// Replace all outgoing relationships of `id`.
pub async fn set_relationships(pool: &Pool, id: Uuid, rels: &[RelationInput]) -> Result<()> {
    let mut tx = db::begin(pool).await?;
    sqlx::query("DELETE FROM content_relationships WHERE from_id=$1").bind(id.to_string()).execute(&mut *tx).await?;
    for (i, r) in rels.iter().enumerate() {
        sqlx::query("INSERT INTO content_relationships (id,from_id,to_id,kind,position) VALUES ($1,$2,$3,$4,$5) ON CONFLICT DO NOTHING")
            .bind(db::new_id())
            .bind(id.to_string())
            .bind(r.to_id.to_string())
            .bind(r.kind.as_deref().unwrap_or("related"))
            .bind(i as i64)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn relationships(pool: &Pool, id: Uuid) -> Result<Value> {
    const COLS: &str = "SELECT c.id, r.kind, c.title, c.slug, c.content_type, c.status FROM content_relationships r JOIN content c";
    let out = sqlx::query(&format!("{COLS} ON c.id=r.to_id WHERE r.from_id=$1 ORDER BY r.position"))
        .bind(id.to_string())
        .fetch_all(pool)
        .await?;
    let inc = sqlx::query(&format!("{COLS} ON c.id=r.from_id WHERE r.to_id=$1"))
        .bind(id.to_string())
        .fetch_all(pool)
        .await?;
    Ok(json!({ "outgoing": db::rows_to_json(&out, &[], &[]), "incoming": db::rows_to_json(&inc, &[], &[]) }))
}

// ---------------------------------------------------------------- scheduled publishing

/// Publish due scheduled content. Returns the number published.
pub async fn publish_scheduled(state: &AppState) -> Result<u64> {
    let ids: Vec<(String,)> = sqlx::query_as(
        "UPDATE content SET status='published', published_at=$1, updated_at=$1
         WHERE status='scheduled' AND publish_at <= $1 RETURNING id",
    )
    .bind(db::now())
    .fetch_all(&state.pool)
    .await?;
    for (id,) in &ids {
        if let Some(v) = get(&state.pool, db::uuid(id)?).await? {
            state.events.emit("content.published", v);
        }
    }
    Ok(ids.len() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn required_validation() {
        let f = json!([{"name":"title","required":true},{"name":"body","required":true}]);
        assert!(validate_required(&f, "T", &json!({"body":"x"})).is_ok());
        assert!(validate_required(&f, "", &json!({"body":"x"})).is_err());
        assert!(validate_required(&f, "T", &json!({})).is_err());
    }
    #[test]
    fn where_clause_numbers_binds() {
        let f = Filters { status: Some("any".into()), search: Some("Hi".into()), author_id: Some(Uuid::nil()), ..Default::default() };
        let (sql, binds) = where_clause("article", &f);
        assert_eq!(binds, vec!["article".to_string(), "%hi%".into(), Uuid::nil().to_string()]);
        assert!(sql.contains("lower(c.title) LIKE $2") && sql.contains("c.author_id = $3") && !sql.contains("c.status"));
        let (sql, binds) = where_clause("article", &Filters::default());
        assert_eq!(binds, vec!["article".to_string(), "published".into()]);
        assert!(sql.ends_with("c.status = $2"));
    }
    #[test]
    fn status_check() {
        assert!(check_status("published").is_ok());
        assert!(check_status("nope").is_err());
    }
}
