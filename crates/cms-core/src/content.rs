//! Content engine: content types, content CRUD, revisions, taxonomy links, relationships, search,
//! scheduled publishing. All read functions return JSON (`serde_json::Value`) so themes/plugins
//! can use them directly.
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::util::slugify;
use crate::{AppState, Error, Result};

const SELECT_JSON: &str = "SELECT jsonb_build_object(
    'id', c.id, 'content_type', c.content_type, 'slug', c.slug, 'title', c.title, 'status', c.status,
    'excerpt', c.excerpt, 'data', c.data, 'seo', c.seo, 'author_id', c.author_id,
    'author_name', u.display_name, 'publish_at', c.publish_at, 'published_at', c.published_at,
    'created_at', c.created_at, 'updated_at', c.updated_at,
    'categories', COALESCE((SELECT jsonb_agg(jsonb_build_object('id',k.id,'slug',k.slug,'name',k.name) ORDER BY k.name)
        FROM content_categories cc JOIN categories k ON k.id = cc.category_id WHERE cc.content_id = c.id), '[]'::jsonb),
    'tags', COALESCE((SELECT jsonb_agg(jsonb_build_object('id',t.id,'slug',t.slug,'name',t.name) ORDER BY t.name)
        FROM content_tags ct JOIN tags t ON t.id = ct.tag_id WHERE ct.content_id = c.id), '[]'::jsonb)
  ) AS j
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
    /// full-text query
    pub search: Option<String>,
    pub author_id: Option<Uuid>,
    /// newest (default) | oldest | title | updated | relevance
    pub order: Option<String>,
}

fn order_clause(f: &Filters) -> &'static str {
    match f.order.as_deref() {
        Some("oldest") => "COALESCE(c.published_at, c.created_at) ASC",
        Some("title") => "c.title ASC",
        Some("updated") => "c.updated_at DESC",
        Some("relevance") if f.search.is_some() => {
            "ts_rank(c.search, websearch_to_tsquery('simple', $5)) DESC"
        }
        _ => "COALESCE(c.published_at, c.created_at) DESC",
    }
}

const WHERE: &str = " WHERE c.content_type = $1
  AND ($2::text = 'any' OR c.status = $2)
  AND ($3::text IS NULL OR EXISTS (SELECT 1 FROM content_categories cc JOIN categories k ON k.id=cc.category_id WHERE cc.content_id=c.id AND k.slug=$3))
  AND ($4::text IS NULL OR EXISTS (SELECT 1 FROM content_tags ct JOIN tags t ON t.id=ct.tag_id WHERE ct.content_id=c.id AND t.slug=$4))
  AND ($5::text IS NULL OR c.search @@ websearch_to_tsquery('simple', $5))
  AND ($6::uuid IS NULL OR c.author_id = $6)";

/// List content of a type as a JSON array.
pub async fn list(pool: &PgPool, content_type: &str, filters: &Filters, limit: i64, offset: i64) -> Result<Value> {
    let sql = format!("{SELECT_JSON}{WHERE} ORDER BY {} LIMIT $7 OFFSET $8", order_clause(filters));
    let rows: Vec<(Value,)> = sqlx::query_as(&sql)
        .bind(content_type)
        .bind(filters.status.as_deref().unwrap_or("published"))
        .bind(filters.category.as_deref())
        .bind(filters.tag.as_deref())
        .bind(filters.search.as_deref())
        .bind(filters.author_id)
        .bind(limit.clamp(1, 500))
        .bind(offset.max(0))
        .fetch_all(pool)
        .await?;
    Ok(Value::Array(rows.into_iter().map(|r| r.0).collect()))
}

/// Count matching content (for pagination).
pub async fn count(pool: &PgPool, content_type: &str, filters: &Filters) -> Result<i64> {
    let sql = format!("SELECT count(*) FROM content c{WHERE}");
    let (n,): (i64,) = sqlx::query_as(&sql)
        .bind(content_type)
        .bind(filters.status.as_deref().unwrap_or("published"))
        .bind(filters.category.as_deref())
        .bind(filters.tag.as_deref())
        .bind(filters.search.as_deref())
        .bind(filters.author_id)
        .fetch_one(pool)
        .await?;
    Ok(n)
}

/// Published content by slug (None if missing / not published).
pub async fn get_by_slug(pool: &PgPool, content_type: &str, slug: &str) -> Result<Option<Value>> {
    let sql = format!("{SELECT_JSON} WHERE c.content_type=$1 AND c.slug=$2 AND c.status='published'");
    let r: Option<(Value,)> = sqlx::query_as(&sql).bind(content_type).bind(slug).fetch_optional(pool).await?;
    Ok(r.map(|r| r.0))
}

/// Any-status lookup by slug (admin use).
pub async fn get_by_slug_any(pool: &PgPool, content_type: &str, slug: &str) -> Result<Option<Value>> {
    let sql = format!("{SELECT_JSON} WHERE c.content_type=$1 AND c.slug=$2");
    let r: Option<(Value,)> = sqlx::query_as(&sql).bind(content_type).bind(slug).fetch_optional(pool).await?;
    Ok(r.map(|r| r.0))
}

pub async fn get(pool: &PgPool, id: Uuid) -> Result<Option<Value>> {
    let sql = format!("{SELECT_JSON} WHERE c.id=$1");
    let r: Option<(Value,)> = sqlx::query_as(&sql).bind(id).fetch_optional(pool).await?;
    Ok(r.map(|r| r.0))
}

// ---------------------------------------------------------------- content types

pub async fn list_types(pool: &PgPool) -> Result<Vec<Value>> {
    let rows: Vec<(Value,)> = sqlx::query_as(
        "SELECT jsonb_build_object('name',name,'label',label,'fields',fields,'plugin_id',plugin_id) FROM content_types ORDER BY name",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(|r| r.0).collect())
}

/// Upsert a content type (used by the REST API and by plugins).
pub async fn register_type(pool: &PgPool, name: &str, label: &str, fields: &Value, plugin_id: Option<&str>) -> Result<()> {
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-') {
        return Err(Error::BadRequest("content type name must be lowercase [a-z0-9_-]".into()));
    }
    if !fields.is_array() {
        return Err(Error::BadRequest("fields must be an array".into()));
    }
    sqlx::query(
        "INSERT INTO content_types (name, label, fields, plugin_id) VALUES ($1,$2,$3,$4)
         ON CONFLICT (name) DO UPDATE SET label=EXCLUDED.label, fields=EXCLUDED.fields,
           plugin_id=COALESCE(EXCLUDED.plugin_id, content_types.plugin_id), updated_at=now()",
    )
    .bind(name)
    .bind(label)
    .bind(fields)
    .bind(plugin_id)
    .execute(pool)
    .await?;
    Ok(())
}

async fn type_fields(pool: &PgPool, name: &str) -> Result<Value> {
    let r: Option<(Value,)> = sqlx::query_as("SELECT fields FROM content_types WHERE name=$1")
        .bind(name)
        .fetch_optional(pool)
        .await?;
    r.map(|r| r.0).ok_or_else(|| Error::BadRequest(format!("unknown content type '{name}'")))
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

async fn unique_slug(tx: &mut Transaction<'_, Postgres>, ctype: &str, base: &str, except: Option<Uuid>) -> Result<String> {
    let mut candidate = base.to_string();
    let mut n = 1;
    loop {
        let (exists,): (bool,) = sqlx::query_as(
            "SELECT EXISTS(SELECT 1 FROM content WHERE content_type=$1 AND slug=$2 AND ($3::uuid IS NULL OR id <> $3))",
        )
        .bind(ctype)
        .bind(&candidate)
        .bind(except)
        .fetch_one(&mut **tx)
        .await?;
        if !exists {
            return Ok(candidate);
        }
        n += 1;
        candidate = format!("{base}-{n}");
    }
}

async fn set_links(tx: &mut Transaction<'_, Postgres>, id: Uuid, cats: &Option<Vec<Uuid>>, tags: &Option<Vec<String>>) -> Result<()> {
    if let Some(cats) = cats {
        sqlx::query("DELETE FROM content_categories WHERE content_id=$1").bind(id).execute(&mut **tx).await?;
        for c in cats {
            sqlx::query("INSERT INTO content_categories (content_id, category_id) VALUES ($1,$2) ON CONFLICT DO NOTHING")
                .bind(id)
                .bind(c)
                .execute(&mut **tx)
                .await?;
        }
    }
    if let Some(tags) = tags {
        sqlx::query("DELETE FROM content_tags WHERE content_id=$1").bind(id).execute(&mut **tx).await?;
        for name in tags.iter().map(|t| t.trim()).filter(|t| !t.is_empty()) {
            let (tag_id,): (Uuid,) = sqlx::query_as(
                "INSERT INTO tags (slug, name) VALUES ($1,$2) ON CONFLICT (slug) DO UPDATE SET slug=EXCLUDED.slug RETURNING id",
            )
            .bind(slugify(name))
            .bind(name)
            .fetch_one(&mut **tx)
            .await?;
            sqlx::query("INSERT INTO content_tags (content_id, tag_id) VALUES ($1,$2) ON CONFLICT DO NOTHING")
                .bind(id)
                .bind(tag_id)
                .execute(&mut **tx)
                .await?;
        }
    }
    Ok(())
}

async fn snapshot(tx: &mut Transaction<'_, Postgres>, id: Uuid, author: Option<Uuid>) -> Result<()> {
    let (snap,): (Value,) = sqlx::query_as(
        "SELECT jsonb_build_object('title',title,'slug',slug,'status',status,'excerpt',excerpt,'data',data,'seo',seo,'publish_at',publish_at)
         FROM content WHERE id=$1",
    )
    .bind(id)
    .fetch_one(&mut **tx)
    .await?;
    sqlx::query(
        "INSERT INTO content_revisions (content_id, revision, snapshot, author_id)
         VALUES ($1, COALESCE((SELECT max(revision) FROM content_revisions WHERE content_id=$1),0)+1, $2, $3)",
    )
    .bind(id)
    .bind(snap)
    .bind(author)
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
    let mut tx = state.pool.begin().await?;
    let base = slugify(input.slug.as_deref().filter(|s| !s.is_empty()).unwrap_or(&input.title));
    let slug = unique_slug(&mut tx, &input.content_type, &base, None).await?;
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO content (content_type, slug, title, status, excerpt, data, seo, author_id, publish_at, published_at)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9, CASE WHEN $4='published' THEN now() END) RETURNING id",
    )
    .bind(&input.content_type)
    .bind(&slug)
    .bind(&input.title)
    .bind(&status)
    .bind(input.excerpt.clone().unwrap_or_default())
    .bind(&data)
    .bind(input.seo.clone().unwrap_or_else(|| json!({})))
    .bind(author)
    .bind(input.publish_at)
    .fetch_one(&mut *tx)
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
    let mut tx = state.pool.begin().await?;
    let slug = match p.slug.as_deref().filter(|s| !s.is_empty()) {
        Some(s) => unique_slug(&mut tx, &ctype, &slugify(s), Some(id)).await?,
        None => current["slug"].as_str().unwrap_or_default().to_string(),
    };
    sqlx::query(
        "UPDATE content SET title=$2, slug=$3, status=$4, excerpt=$5, data=$6, seo=$7, publish_at=$8,
           published_at = CASE WHEN $4='published' AND published_at IS NULL THEN now()
                               WHEN $4 IN ('draft','scheduled') THEN NULL ELSE published_at END,
           updated_at=now() WHERE id=$1",
    )
    .bind(id)
    .bind(&title)
    .bind(&slug)
    .bind(&status)
    .bind(p.excerpt.clone().unwrap_or_else(|| current["excerpt"].as_str().unwrap_or("").to_string()))
    .bind(&data)
    .bind(p.seo.clone().unwrap_or_else(|| current["seo"].clone()))
    .bind(publish_at)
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
    sqlx::query("DELETE FROM content WHERE id=$1").bind(id).execute(&state.pool).await?;
    state.events.emit("content.deleted", existing);
    Ok(())
}

// ---------------------------------------------------------------- revisions

pub async fn revisions(pool: &PgPool, id: Uuid) -> Result<Vec<Value>> {
    let rows: Vec<(Value,)> = sqlx::query_as(
        "SELECT jsonb_build_object('revision',revision,'snapshot',snapshot,'author_id',author_id,'created_at',created_at)
         FROM content_revisions WHERE content_id=$1 ORDER BY revision DESC",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(|r| r.0).collect())
}

pub async fn restore_revision(state: &AppState, id: Uuid, revision: i32, author: Option<Uuid>) -> Result<Value> {
    let r: Option<(Value,)> = sqlx::query_as("SELECT snapshot FROM content_revisions WHERE content_id=$1 AND revision=$2")
        .bind(id)
        .bind(revision)
        .fetch_optional(&state.pool)
        .await?;
    let (s,) = r.ok_or_else(|| Error::NotFound("revision".into()))?;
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
pub async fn set_relationships(pool: &PgPool, id: Uuid, rels: &[RelationInput]) -> Result<()> {
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM content_relationships WHERE from_id=$1").bind(id).execute(&mut *tx).await?;
    for (i, r) in rels.iter().enumerate() {
        sqlx::query("INSERT INTO content_relationships (from_id,to_id,kind,position) VALUES ($1,$2,$3,$4) ON CONFLICT DO NOTHING")
            .bind(id)
            .bind(r.to_id)
            .bind(r.kind.as_deref().unwrap_or("related"))
            .bind(i as i32)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn relationships(pool: &PgPool, id: Uuid) -> Result<Value> {
    let out: Vec<(Value,)> = sqlx::query_as(
        "SELECT jsonb_build_object('id',c.id,'kind',r.kind,'title',c.title,'slug',c.slug,'content_type',c.content_type,'status',c.status)
         FROM content_relationships r JOIN content c ON c.id=r.to_id WHERE r.from_id=$1 ORDER BY r.position",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;
    let inc: Vec<(Value,)> = sqlx::query_as(
        "SELECT jsonb_build_object('id',c.id,'kind',r.kind,'title',c.title,'slug',c.slug,'content_type',c.content_type,'status',c.status)
         FROM content_relationships r JOIN content c ON c.id=r.from_id WHERE r.to_id=$1",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;
    Ok(json!({ "outgoing": out.into_iter().map(|r| r.0).collect::<Vec<_>>(), "incoming": inc.into_iter().map(|r| r.0).collect::<Vec<_>>() }))
}

// ---------------------------------------------------------------- scheduled publishing

/// Publish due scheduled content. Returns the number published.
pub async fn publish_scheduled(state: &AppState) -> Result<u64> {
    let ids: Vec<(Uuid,)> = sqlx::query_as(
        "UPDATE content SET status='published', published_at=now(), updated_at=now()
         WHERE status='scheduled' AND publish_at <= now() RETURNING id",
    )
    .fetch_all(&state.pool)
    .await?;
    for (id,) in &ids {
        if let Some(v) = get(&state.pool, *id).await? {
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
    fn status_check() {
        assert!(check_status("published").is_ok());
        assert!(check_status("nope").is_err());
    }
}
