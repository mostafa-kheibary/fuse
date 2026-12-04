//! Media library: validated uploads stored through a [`Storage`] backend.
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

use crate::storage::{LocalStorage, Storage};
use crate::{AppState, Error, Result};

const ALLOWED_PREFIXES: &[&str] = &["image/", "video/", "audio/"];
const ALLOWED_EXACT: &[&str] = &[
    "application/pdf",
    "text/plain",
    "text/csv",
    "application/zip",
    "application/json",
    "application/msword",
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    "application/vnd.openxmlformats-officedocument.presentationml.presentation",
];

pub fn mime_allowed(mime: &str) -> bool {
    if mime == "image/svg+xml" {
        return false; // can carry scripts
    }
    ALLOWED_PREFIXES.iter().any(|p| mime.starts_with(p)) || ALLOWED_EXACT.contains(&mime)
}

/// Reject files whose magic bytes contradict a claimed common type.
pub fn sniff_ok(mime: &str, b: &[u8]) -> bool {
    match mime {
        "image/png" => b.starts_with(&[0x89, b'P', b'N', b'G']),
        "image/jpeg" => b.starts_with(&[0xFF, 0xD8, 0xFF]),
        "image/gif" => b.starts_with(b"GIF8"),
        "image/webp" => b.len() > 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP",
        "application/pdf" => b.starts_with(b"%PDF"),
        _ => true,
    }
}

pub fn ext_of(name: &str) -> String {
    name.rsplit_once('.')
        .map(|(_, e)| e.chars().filter(|c| c.is_ascii_alphanumeric()).take(8).collect::<String>().to_lowercase())
        .unwrap_or_default()
}

pub fn storage(state: &AppState) -> LocalStorage {
    LocalStorage::new(state.config.media_dir())
}

pub fn to_json(id: Uuid, key: &str, name: &str, mime: &str, size: i64, alt: &str, meta: &Value, created: Value) -> Value {
    json!({"id":id,"url":format!("/media/{key}"),"storage_key":key,"original_name":name,"mime":mime,"size":size,"alt":alt,"metadata":meta,"created_at":created})
}

pub async fn upload(state: &AppState, user: Option<Uuid>, name: &str, mime: &str, bytes: &[u8]) -> Result<Value> {
    if bytes.is_empty() {
        return Err(Error::BadRequest("empty file".into()));
    }
    if bytes.len() > state.config.max_upload_bytes {
        return Err(Error::BadRequest(format!("file exceeds {} bytes", state.config.max_upload_bytes)));
    }
    let mime = mime.split(';').next().unwrap_or("").trim().to_lowercase();
    if !mime_allowed(&mime) {
        return Err(Error::BadRequest(format!("mime type '{mime}' is not allowed")));
    }
    if !sniff_ok(&mime, bytes) {
        return Err(Error::BadRequest("file content does not match its declared type".into()));
    }
    let ext = ext_of(name);
    let now = chrono::Utc::now();
    let key = format!(
        "{}/{}{}",
        now.format("%Y/%m"),
        Uuid::new_v4(),
        if ext.is_empty() { String::new() } else { format!(".{ext}") }
    );
    storage(state).put(&key, bytes).await?;
    let ins: std::result::Result<(Value,), sqlx::Error> = sqlx::query_as(
        "INSERT INTO media (storage_key, original_name, mime, size, uploaded_by) VALUES ($1,$2,$3,$4,$5)
         RETURNING jsonb_build_object('id',id,'url','/media/'||storage_key,'storage_key',storage_key,'original_name',original_name,
           'mime',mime,'size',size,'alt',alt,'metadata',metadata,'created_at',created_at)",
    )
    .bind(&key)
    .bind(name)
    .bind(&mime)
    .bind(bytes.len() as i64)
    .bind(user)
    .fetch_one(&state.pool)
    .await;
    match ins {
        Ok((v,)) => {
            state.events.emit("media.uploaded", v.clone());
            Ok(v)
        }
        Err(e) => {
            let _ = storage(state).delete(&key).await;
            Err(e.into())
        }
    }
}

const SEL: &str = "SELECT jsonb_build_object('id',id,'url','/media/'||storage_key,'storage_key',storage_key,'original_name',original_name,
  'mime',mime,'size',size,'alt',alt,'metadata',metadata,'created_at',created_at) FROM media";

pub async fn list(pool: &PgPool, mime_prefix: Option<&str>, limit: i64, offset: i64) -> Result<Vec<Value>> {
    let rows: Vec<(Value,)> = sqlx::query_as(&format!(
        "{SEL} WHERE ($1::text IS NULL OR mime LIKE $1 || '%') ORDER BY created_at DESC LIMIT $2 OFFSET $3"
    ))
    .bind(mime_prefix)
    .bind(limit.clamp(1, 200))
    .bind(offset.max(0))
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(|r| r.0).collect())
}

pub async fn get(pool: &PgPool, id: Uuid) -> Result<Option<Value>> {
    let r: Option<(Value,)> = sqlx::query_as(&format!("{SEL} WHERE id=$1")).bind(id).fetch_optional(pool).await?;
    Ok(r.map(|r| r.0))
}

pub async fn update_alt(pool: &PgPool, id: Uuid, alt: &str) -> Result<Value> {
    sqlx::query("UPDATE media SET alt=$2 WHERE id=$1").bind(id).bind(alt).execute(pool).await?;
    get(pool, id).await?.ok_or_else(|| Error::NotFound("media".into()))
}

pub async fn delete(state: &AppState, id: Uuid) -> Result<()> {
    let r: Option<(String,)> = sqlx::query_as("DELETE FROM media WHERE id=$1 RETURNING storage_key")
        .bind(id)
        .fetch_optional(&state.pool)
        .await?;
    let (key,) = r.ok_or_else(|| Error::NotFound("media".into()))?;
    storage(state).delete(&key).await?;
    state.events.emit("media.deleted", json!({"id": id}));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mimes() {
        assert!(mime_allowed("image/png") && mime_allowed("application/pdf"));
        assert!(!mime_allowed("image/svg+xml") && !mime_allowed("application/x-sh"));
        assert!(sniff_ok("image/png", &[0x89, b'P', b'N', b'G', 1]));
        assert!(!sniff_ok("image/png", b"<html>"));
        assert_eq!(ext_of("a.b.PNG"), "png");
    }
}
