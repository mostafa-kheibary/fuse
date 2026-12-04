use axum::{
    extract::{DefaultBodyLimit, Multipart, Path, Query, State},
    routing::get,
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::auth::CurrentUser;
use crate::{audit, media, AppState, Error, Result};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/media", get(list).post(upload).layer(DefaultBodyLimit::max(64 * 1024 * 1024)))
        .route("/media/:id", get(get_one).put(update).delete(remove))
}

#[derive(Deserialize)]
struct Q {
    mime: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
}

async fn list(State(st): State<AppState>, u: CurrentUser, Query(q): Query<Q>) -> Result<Json<Value>> {
    u.require("media.read")?;
    Ok(Json(Value::Array(media::list(&st.pool, q.mime.as_deref(), q.limit.unwrap_or(50), q.offset.unwrap_or(0)).await?)))
}

async fn get_one(State(st): State<AppState>, u: CurrentUser, Path(id): Path<Uuid>) -> Result<Json<Value>> {
    u.require("media.read")?;
    media::get(&st.pool, id).await?.map(Json).ok_or_else(|| Error::NotFound("media".into()))
}

/// multipart/form-data with a `file` part (extra parts ignored).
async fn upload(State(st): State<AppState>, u: CurrentUser, mut mp: Multipart) -> Result<Json<Value>> {
    u.require("media.upload")?;
    while let Some(field) = mp.next_field().await.map_err(|e| Error::BadRequest(e.to_string()))? {
        if field.name() != Some("file") {
            continue;
        }
        let name = field.file_name().unwrap_or("upload").to_string();
        let mime = field
            .content_type()
            .map(|m| m.to_string())
            .unwrap_or_else(|| "application/octet-stream".into());
        let bytes = field.bytes().await.map_err(|e| Error::BadRequest(e.to_string()))?;
        let v = media::upload(&st, Some(u.id), &name, &mime, &bytes).await?;
        audit::log(&st.pool, Some(u.id), "media.uploaded", "media", v["id"].as_str(), json!({"name": name})).await;
        return Ok(Json(v));
    }
    Err(Error::BadRequest("multipart field 'file' required".into()))
}

#[derive(Deserialize)]
struct Alt {
    alt: String,
}

async fn update(State(st): State<AppState>, u: CurrentUser, Path(id): Path<Uuid>, Json(b): Json<Alt>) -> Result<Json<Value>> {
    u.require("media.upload")?;
    Ok(Json(media::update_alt(&st.pool, id, &b.alt).await?))
}

async fn remove(State(st): State<AppState>, u: CurrentUser, Path(id): Path<Uuid>) -> Result<Json<Value>> {
    u.require("media.delete")?;
    media::delete(&st, id).await?;
    audit::log(&st.pool, Some(u.id), "media.deleted", "media", Some(&id.to_string()), json!({})).await;
    Ok(Json(json!({"ok": true})))
}
