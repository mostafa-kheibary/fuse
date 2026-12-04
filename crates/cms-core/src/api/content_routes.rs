use axum::{
    extract::{Path, Query, State},
    routing::{get, post, put},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::auth::{CurrentUser, OptionalUser};
use crate::content::{self, ContentInput, ContentPatch, Filters, RelationInput};
use crate::util::slugify;
use crate::db;
use crate::{audit, AppState, Error, Result};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/content-types", get(list_types).post(upsert_type))
        .route("/content-types/:name", put(update_type).delete(delete_type))
        .route("/content", get(list_content).post(create_content))
        .route("/content/by-slug/:ctype/:slug", get(by_slug))
        .route("/content/:id", get(get_content).put(update_content).delete(delete_content))
        .route("/content/:id/publish", post(publish))
        .route("/content/:id/unpublish", post(unpublish))
        .route("/content/:id/revisions", get(revisions))
        .route("/content/:id/revisions/:rev/restore", post(restore))
        .route("/content/:id/relationships", get(get_rels).put(put_rels))
        .route("/search", get(search))
        .route("/categories", get(list_categories).post(create_category))
        .route("/categories/:id", put(update_category).delete(delete_category))
        .route("/tags", get(list_tags).post(create_tag))
        .route("/tags/:id", put(update_tag).delete(delete_tag))
}

// ------------------------------------------------------------- content types

async fn list_types(State(st): State<AppState>) -> Result<Json<Value>> {
    Ok(Json(Value::Array(content::list_types(&st.pool).await?)))
}

#[derive(Deserialize)]
struct TypeBody {
    name: Option<String>,
    label: String,
    fields: Value,
}

async fn upsert_type(State(st): State<AppState>, u: CurrentUser, Json(b): Json<TypeBody>) -> Result<Json<Value>> {
    u.require("content_types.manage")?;
    let name = b.name.ok_or_else(|| Error::BadRequest("name required".into()))?;
    content::register_type(&st.pool, &name, &b.label, &b.fields, None).await?;
    audit::log(&st.pool, Some(u.id), "content_type.saved", "content_type", Some(&name), json!({})).await;
    Ok(Json(json!({"name": name, "label": b.label, "fields": b.fields})))
}

async fn update_type(State(st): State<AppState>, u: CurrentUser, Path(name): Path<String>, Json(mut b): Json<TypeBody>) -> Result<Json<Value>> {
    b.name = Some(name);
    upsert_type(State(st), u, Json(b)).await
}

async fn delete_type(State(st): State<AppState>, u: CurrentUser, Path(name): Path<String>) -> Result<Json<Value>> {
    u.require("content_types.manage")?;
    let (n,): (i64,) = sqlx::query_as("SELECT count(*) FROM content WHERE content_type=$1").bind(&name).fetch_one(&st.pool).await?;
    if n > 0 {
        return Err(Error::Conflict(format!("{n} content items use this type")));
    }
    sqlx::query("DELETE FROM content_types WHERE name=$1").bind(&name).execute(&st.pool).await?;
    audit::log(&st.pool, Some(u.id), "content_type.deleted", "content_type", Some(&name), json!({})).await;
    Ok(Json(json!({"ok": true})))
}

// ------------------------------------------------------------- content

#[derive(Deserialize)]
struct ListQuery {
    #[serde(rename = "type")]
    ctype: Option<String>,
    status: Option<String>,
    category: Option<String>,
    tag: Option<String>,
    q: Option<String>,
    author_id: Option<Uuid>,
    order: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
}

fn filters(q: &ListQuery, can_see_all: bool) -> Filters {
    // Anonymous users only ever see published content.
    let status = if can_see_all { Some(q.status.clone().unwrap_or_else(|| "any".into())) } else { None };
    Filters {
        status,
        category: q.category.clone(),
        tag: q.tag.clone(),
        search: q.q.clone().filter(|s| !s.trim().is_empty()),
        author_id: q.author_id,
        order: q.order.clone(),
    }
}

async fn list_content(State(st): State<AppState>, OptionalUser(u): OptionalUser, Query(q): Query<ListQuery>) -> Result<Json<Value>> {
    let ctype = q.ctype.clone().unwrap_or_else(|| "article".into());
    let f = filters(&q, u.as_ref().map(|u| u.can("content.read")).unwrap_or(false));
    let (limit, offset) = (q.limit.unwrap_or(20).clamp(1, 200), q.offset.unwrap_or(0).max(0));
    let items = content::list(&st.pool, &ctype, &f, limit, offset).await?;
    let total = content::count(&st.pool, &ctype, &f).await?;
    Ok(Json(json!({"items": items, "total": total, "limit": limit, "offset": offset})))
}

async fn search(State(st): State<AppState>, OptionalUser(u): OptionalUser, Query(mut q): Query<ListQuery>) -> Result<Json<Value>> {
    if q.q.as_deref().unwrap_or("").trim().is_empty() {
        return Err(Error::BadRequest("q required".into()));
    }
    q.order = Some("relevance".into());
    list_content(State(st), OptionalUser(u), Query(q)).await
}

async fn by_slug(State(st): State<AppState>, OptionalUser(u): OptionalUser, Path((ctype, slug)): Path<(String, String)>) -> Result<Json<Value>> {
    let can_all = u.as_ref().map(|u| u.can("content.read")).unwrap_or(false);
    let v = if can_all {
        content::get_by_slug_any(&st.pool, &ctype, &slug).await?
    } else {
        content::get_by_slug(&st.pool, &ctype, &slug).await?
    };
    v.map(Json).ok_or_else(|| Error::NotFound("content".into()))
}

async fn get_content(State(st): State<AppState>, OptionalUser(u): OptionalUser, Path(id): Path<Uuid>) -> Result<Json<Value>> {
    let v = content::get(&st.pool, id).await?.ok_or_else(|| Error::NotFound("content".into()))?;
    let can_all = u.as_ref().map(|u| u.can("content.read")).unwrap_or(false);
    if !can_all && v["status"] != "published" {
        return Err(Error::NotFound("content".into()));
    }
    Ok(Json(v))
}

/// Authors (without content.update) may only change their own content.
async fn check_edit(st: &AppState, u: &CurrentUser, id: Uuid) -> Result<()> {
    if u.can("content.update") {
        return Ok(());
    }
    u.require("content.create")?;
    let owner: Option<(Option<String>,)> =
        sqlx::query_as("SELECT author_id FROM content WHERE id=$1").bind(id.to_string()).fetch_optional(&st.pool).await?;
    match owner {
        Some((Some(a),)) if a == u.id.to_string() => Ok(()),
        Some(_) => Err(Error::Forbidden("you can only edit your own content".into())),
        None => Err(Error::NotFound("content".into())),
    }
}

fn needs_publish(status: Option<&str>) -> bool {
    matches!(status, Some("published") | Some("scheduled"))
}

async fn create_content(State(st): State<AppState>, u: CurrentUser, Json(b): Json<ContentInput>) -> Result<Json<Value>> {
    u.require("content.create")?;
    if needs_publish(b.status.as_deref()) {
        u.require("content.publish")?;
    }
    let v = content::create(&st, b, Some(u.id)).await?;
    audit::log(&st.pool, Some(u.id), "content.created", "content", v["id"].as_str(), json!({"title": v["title"]})).await;
    Ok(Json(v))
}

async fn update_content(State(st): State<AppState>, u: CurrentUser, Path(id): Path<Uuid>, Json(b): Json<ContentPatch>) -> Result<Json<Value>> {
    check_edit(&st, &u, id).await?;
    if needs_publish(b.status.as_deref()) {
        u.require("content.publish")?;
    }
    let v = content::update(&st, id, b, Some(u.id)).await?;
    audit::log(&st.pool, Some(u.id), "content.updated", "content", Some(&id.to_string()), json!({})).await;
    Ok(Json(v))
}

async fn delete_content(State(st): State<AppState>, u: CurrentUser, Path(id): Path<Uuid>) -> Result<Json<Value>> {
    u.require("content.delete")?;
    content::delete(&st, id).await?;
    audit::log(&st.pool, Some(u.id), "content.deleted", "content", Some(&id.to_string()), json!({})).await;
    Ok(Json(json!({"ok": true})))
}

async fn publish(State(st): State<AppState>, u: CurrentUser, Path(id): Path<Uuid>) -> Result<Json<Value>> {
    u.require("content.publish")?;
    let v = content::set_status(&st, id, "published", Some(u.id)).await?;
    audit::log(&st.pool, Some(u.id), "content.published", "content", Some(&id.to_string()), json!({})).await;
    Ok(Json(v))
}

async fn unpublish(State(st): State<AppState>, u: CurrentUser, Path(id): Path<Uuid>) -> Result<Json<Value>> {
    u.require("content.publish")?;
    let v = content::set_status(&st, id, "draft", Some(u.id)).await?;
    audit::log(&st.pool, Some(u.id), "content.unpublished", "content", Some(&id.to_string()), json!({})).await;
    Ok(Json(v))
}

async fn revisions(State(st): State<AppState>, u: CurrentUser, Path(id): Path<Uuid>) -> Result<Json<Value>> {
    u.require("content.read")?;
    Ok(Json(Value::Array(content::revisions(&st.pool, id).await?)))
}

async fn restore(State(st): State<AppState>, u: CurrentUser, Path((id, rev)): Path<(Uuid, i32)>) -> Result<Json<Value>> {
    check_edit(&st, &u, id).await?;
    let v = content::restore_revision(&st, id, rev, Some(u.id)).await?;
    audit::log(&st.pool, Some(u.id), "content.restored", "content", Some(&id.to_string()), json!({"revision": rev})).await;
    Ok(Json(v))
}

async fn get_rels(State(st): State<AppState>, u: CurrentUser, Path(id): Path<Uuid>) -> Result<Json<Value>> {
    u.require("content.read")?;
    Ok(Json(content::relationships(&st.pool, id).await?))
}

async fn put_rels(State(st): State<AppState>, u: CurrentUser, Path(id): Path<Uuid>, Json(b): Json<Vec<RelationInput>>) -> Result<Json<Value>> {
    check_edit(&st, &u, id).await?;
    content::set_relationships(&st.pool, id, &b).await?;
    Ok(Json(content::relationships(&st.pool, id).await?))
}

// ------------------------------------------------------------- taxonomy

#[derive(Deserialize)]
struct TermBody {
    name: String,
    slug: Option<String>,
    description: Option<String>,
    parent_id: Option<Uuid>,
}

async fn list_categories(State(st): State<AppState>) -> Result<Json<Value>> {
    let rows = sqlx::query(
        "SELECT c.id, c.slug, c.name, c.description, c.parent_id,
           (SELECT count(*) FROM content_categories cc JOIN content x ON x.id=cc.content_id WHERE cc.category_id=c.id AND x.status='published') AS count
         FROM categories c ORDER BY c.name",
    )
    .fetch_all(&st.pool)
    .await?;
    Ok(Json(Value::Array(db::rows_to_json(&rows, &[], &[]))))
}

async fn create_category(State(st): State<AppState>, u: CurrentUser, Json(b): Json<TermBody>) -> Result<Json<Value>> {
    u.require("taxonomy.manage")?;
    let slug = slugify(b.slug.as_deref().unwrap_or(&b.name));
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO categories (id,slug,name,description,parent_id,created_at) VALUES ($1,$2,$3,$4,$5,$6)")
        .bind(id.to_string())
        .bind(&slug)
        .bind(&b.name)
        .bind(b.description.clone().unwrap_or_default())
        .bind(b.parent_id.map(|p| p.to_string()))
        .bind(db::now())
        .execute(&st.pool)
        .await?;
    audit::log(&st.pool, Some(u.id), "category.created", "category", Some(&id.to_string()), json!({})).await;
    Ok(Json(json!({"id": id, "slug": slug, "name": b.name})))
}

async fn update_category(State(st): State<AppState>, u: CurrentUser, Path(id): Path<Uuid>, Json(b): Json<TermBody>) -> Result<Json<Value>> {
    u.require("taxonomy.manage")?;
    if b.parent_id == Some(id) {
        return Err(Error::BadRequest("category cannot be its own parent".into()));
    }
    let slug = slugify(b.slug.as_deref().unwrap_or(&b.name));
    let r = sqlx::query("UPDATE categories SET slug=$2, name=$3, description=COALESCE($4,description), parent_id=$5 WHERE id=$1")
        .bind(id.to_string())
        .bind(&slug)
        .bind(&b.name)
        .bind(b.description.as_deref())
        .bind(b.parent_id.map(|p| p.to_string()))
        .execute(&st.pool)
        .await?;
    if r.rows_affected() == 0 {
        return Err(Error::NotFound("category".into()));
    }
    Ok(Json(json!({"id": id, "slug": slug, "name": b.name})))
}

async fn delete_category(State(st): State<AppState>, u: CurrentUser, Path(id): Path<Uuid>) -> Result<Json<Value>> {
    u.require("taxonomy.manage")?;
    sqlx::query("DELETE FROM categories WHERE id=$1").bind(id.to_string()).execute(&st.pool).await?;
    Ok(Json(json!({"ok": true})))
}

async fn list_tags(State(st): State<AppState>) -> Result<Json<Value>> {
    let rows = sqlx::query(
        "SELECT t.id, t.slug, t.name,
           (SELECT count(*) FROM content_tags ct JOIN content x ON x.id=ct.content_id WHERE ct.tag_id=t.id AND x.status='published') AS count
         FROM tags t ORDER BY t.name",
    )
    .fetch_all(&st.pool)
    .await?;
    Ok(Json(Value::Array(db::rows_to_json(&rows, &[], &[]))))
}

async fn create_tag(State(st): State<AppState>, u: CurrentUser, Json(b): Json<TermBody>) -> Result<Json<Value>> {
    u.require("taxonomy.manage")?;
    let slug = slugify(b.slug.as_deref().unwrap_or(&b.name));
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO tags (id,slug,name,created_at) VALUES ($1,$2,$3,$4)")
        .bind(id.to_string())
        .bind(&slug)
        .bind(&b.name)
        .bind(db::now())
        .execute(&st.pool)
        .await?;
    Ok(Json(json!({"id": id, "slug": slug, "name": b.name})))
}

async fn update_tag(State(st): State<AppState>, u: CurrentUser, Path(id): Path<Uuid>, Json(b): Json<TermBody>) -> Result<Json<Value>> {
    u.require("taxonomy.manage")?;
    let slug = slugify(b.slug.as_deref().unwrap_or(&b.name));
    let r = sqlx::query("UPDATE tags SET slug=$2, name=$3 WHERE id=$1").bind(id.to_string()).bind(&slug).bind(&b.name).execute(&st.pool).await?;
    if r.rows_affected() == 0 {
        return Err(Error::NotFound("tag".into()));
    }
    Ok(Json(json!({"id": id, "slug": slug, "name": b.name})))
}

async fn delete_tag(State(st): State<AppState>, u: CurrentUser, Path(id): Path<Uuid>) -> Result<Json<Value>> {
    u.require("taxonomy.manage")?;
    sqlx::query("DELETE FROM tags WHERE id=$1").bind(id.to_string()).execute(&st.pool).await?;
    Ok(Json(json!({"ok": true})))
}
