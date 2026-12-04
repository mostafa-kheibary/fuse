//! HTTP surface: public SSR fallback, /themes-assets, /api/v1/themes, /api/v1/theme-editor.
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

use axum::extract::{DefaultBodyLimit, Multipart, Path as AxPath, Query};
use axum::Extension;
use axum::http::{header, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use cms_core::auth::{CurrentUser, OptionalUser};
use cms_core::{archive, audit, ApiResult, Error};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use uuid::Uuid;

use crate::{store, ThemeInfo, ThemeManager, ASSET_PREFIX};

pub fn router(m: ThemeManager) -> Router {
    Router::new()
        .route("/api/v1/themes", get(list_themes))
        .route("/api/v1/themes/install", post(install).layer(DefaultBodyLimit::max(archive::MAX_UPLOAD_BYTES + 1024 * 1024)))
        .route("/api/v1/themes/:id", delete(delete_theme))
        .route("/api/v1/themes/:id/activate", post(activate))
        .route("/api/v1/themes/:id/build", post(build))
        .route("/api/v1/themes/:id/generate-static", post(generate_static))
        .route("/api/v1/themes/cache/clear", post(clear_cache))
        .route("/api/v1/theme-editor/fields", get(editor_fields))
        .route("/api/v1/theme-editor/values", get(editor_values))
        .route("/api/v1/theme-editor/draft", get(get_draft).put(put_draft).delete(delete_draft))
        .route("/api/v1/theme-editor/publish", post(publish))
        .route("/api/v1/theme-editor/revisions", get(list_revisions))
        .route("/api/v1/theme-editor/revisions/:id/restore", post(restore))
        .route("/api/v1/theme-editor/preview", get(preview))
        .route(&format!("{ASSET_PREFIX}/:theme/*path"), get(asset))
        .fallback(public)
        .layer(Extension(m.clone()))
        .with_state(m.app.clone())
}

async fn require_theme_admin(u: &CurrentUser) -> ApiResult<()> {
    u.require("themes.manage")
}

async fn editor_theme(m: &ThemeManager) -> ApiResult<ThemeInfo> {
    m.ready().await?;
    m.active_theme().await.ok_or_else(|| Error::NotFound("no active theme".into()))
}

// ---------- themes ----------
fn theme_json(t: &ThemeInfo, active: Option<&str>) -> Value {
    json!({
        "id": t.manifest.id, "name": t.manifest.name, "version": t.manifest.version,
        "description": t.manifest.description, "author": t.manifest.author,
        "built": t.built(), "active": active == Some(t.manifest.id.as_str()),
        "pages": t.build_info().map(|b| b["pages"].clone()).unwrap_or(json!([])),
    })
}

async fn list_themes(Extension(m): Extension<ThemeManager>, u: CurrentUser) -> ApiResult<Json<Value>> {
    require_theme_admin(&u).await?;
    let active = m.active_id().await;
    let items: Vec<Value> = m.scan().iter().map(|t| theme_json(t, active.as_deref())).collect();
    Ok(Json(json!({"items": items, "active": active, "engine": m.engine.name()})))
}

/// Upload a theme archive (multipart field `file`). Same shape as one item of GET /themes plus
/// `upgraded` and `build_log`; `built: false` means the build failed and `build_log` says why.
async fn install(Extension(m): Extension<ThemeManager>, u: CurrentUser, mp: Multipart) -> ApiResult<Json<Value>> {
    require_theme_admin(&u).await?;
    let (name, bytes) = archive::read_upload(mp).await?;
    let r = m.install_archive(bytes, name).await?;
    let t = m.theme(&r.id).ok_or_else(|| Error::Internal(format!("theme {} missing after install", r.id)))?;
    let action = if r.upgraded { "theme.upgraded" } else { "theme.installed" };
    audit::log(&m.app.pool, Some(u.id), action, "theme", Some(&r.id), json!({"version": t.manifest.version, "built": r.built})).await;
    m.app.events.emit("theme.installed", json!({"theme": r.id, "version": t.manifest.version, "upgraded": r.upgraded, "built": r.built}));
    let mut v = theme_json(&t, m.active_id().await.as_deref());
    v["built"] = json!(r.built && t.built());
    v["upgraded"] = json!(r.upgraded);
    v["build_log"] = json!(r.build_log);
    Ok(Json(v))
}

async fn delete_theme(Extension(m): Extension<ThemeManager>, u: CurrentUser, AxPath(id): AxPath<String>) -> ApiResult<Json<Value>> {
    require_theme_admin(&u).await?;
    let settings = m.delete(&id).await?;
    audit::log(&m.app.pool, Some(u.id), "theme.deleted", "theme", Some(&id), json!({"settings_deleted": settings})).await;
    m.app.events.emit("theme.deleted", json!({"theme": id}));
    Ok(Json(json!({"id": id, "deleted": true, "settings_deleted": settings})))
}

async fn activate(Extension(m): Extension<ThemeManager>, u: CurrentUser, AxPath(id): AxPath<String>) -> ApiResult<Json<Value>> {
    require_theme_admin(&u).await?;
    m.activate(&id).await.map_err(|e| Error::BadRequest(e.to_string()))?;
    Ok(Json(json!({"active": id})))
}

async fn build(Extension(m): Extension<ThemeManager>, u: CurrentUser, AxPath(id): AxPath<String>) -> ApiResult<Json<Value>> {
    require_theme_admin(&u).await?;
    let log = m.build(&id).await.map_err(|e| Error::BadRequest(e.to_string()))?;
    Ok(Json(json!({"built": id, "log": log})))
}

async fn generate_static(Extension(m): Extension<ThemeManager>, u: CurrentUser, AxPath(id): AxPath<String>) -> ApiResult<Json<Value>> {
    require_theme_admin(&u).await?;
    m.ready().await?;
    let t = m.theme(&id).ok_or_else(|| Error::NotFound("theme not found".into()))?;
    let paths = m.generate_static(&t).await?;
    Ok(Json(json!({"generated": paths.len(), "paths": paths})))
}

async fn clear_cache(Extension(m): Extension<ThemeManager>, u: CurrentUser) -> ApiResult<Json<Value>> {
    require_theme_admin(&u).await?;
    m.invalidate_all().await;
    Ok(Json(json!({"ok": true})))
}

// ---------- theme editor ----------
/// Fields grouped by page for the editor navigation. Fields declared in shared
/// components/layouts go to the pseudo-page "global".
fn grouped_pages(t: &ThemeInfo) -> Vec<Value> {
    let fields = t.fields();
    let mut pages: Vec<(String, String, String, Vec<Value>)> = vec![("global".into(), "Site-wide".into(), "/".into(), vec![])];
    let build = t.build_info();
    let names: Vec<String> = build
        .as_ref()
        .and_then(|b| b["pages"].as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
        .unwrap_or_default();
    for n in names {
        // preview path: first route for this page that has no params, else "/"
        let path = t.manifest.routes.iter().find(|r| r.page == n && !r.pattern.contains(':')).map(|r| r.pattern.clone()).unwrap_or_else(|| "/".into());
        pages.push((n.clone(), n, path, vec![]));
    }
    for f in fields {
        let target = f["page"].as_str().unwrap_or("global").to_string();
        match pages.iter_mut().find(|p| p.0 == target) {
            Some(p) => p.3.push(f),
            None => pages[0].3.push(f),
        }
    }
    pages
        .into_iter()
        .filter(|p| !p.3.is_empty())
        .map(|(id, title, path, fields)| json!({"id": id, "title": title, "path": path, "fields": fields}))
        .collect()
}

async fn editor_fields(Extension(m): Extension<ThemeManager>, u: CurrentUser) -> ApiResult<Json<Value>> {
    require_theme_admin(&u).await?;
    let t = editor_theme(&m).await?;
    Ok(Json(json!({"theme": t.manifest.id, "pages": grouped_pages(&t), "fields": t.fields()})))
}

async fn editor_values(Extension(m): Extension<ThemeManager>, u: CurrentUser) -> ApiResult<Json<Value>> {
    require_theme_admin(&u).await?;
    let t = editor_theme(&m).await?;
    let id = &t.manifest.id;
    let published = store::published(&m.app.pool, id).await?;
    let draft = store::draft(&m.app.pool, id).await?;
    let effective = store::overlay(published.clone(), &draft);
    Ok(Json(json!({"theme": id, "values": effective, "published": published, "draft": draft, "has_draft": !draft.is_empty()})))
}

async fn get_draft(Extension(m): Extension<ThemeManager>, u: CurrentUser) -> ApiResult<Json<Value>> {
    require_theme_admin(&u).await?;
    let t = editor_theme(&m).await?;
    let d = store::draft(&m.app.pool, &t.manifest.id).await?;
    Ok(Json(json!({"theme": t.manifest.id, "values": d})))
}

#[derive(Deserialize)]
struct DraftBody {
    values: Map<String, Value>,
}

async fn put_draft(Extension(m): Extension<ThemeManager>, u: CurrentUser, Json(body): Json<DraftBody>) -> ApiResult<Json<Value>> {
    require_theme_admin(&u).await?;
    let t = editor_theme(&m).await?;
    let defs: HashMap<String, Value> = t.fields().into_iter().filter_map(|f| Some((f["key"].as_str()?.to_string(), f))).collect();
    for (k, v) in &body.values {
        let def = defs.get(k).ok_or_else(|| Error::BadRequest(format!("unknown field {k}")))?;
        store::validate_value(def, v).map_err(Error::BadRequest)?;
    }
    store::set_draft(&m.app.pool, &t.manifest.id, &body.values).await?;
    m.app.events.emit("theme.draft_saved", json!({"theme": t.manifest.id}));
    Ok(Json(json!({"saved": body.values.len()})))
}

async fn delete_draft(Extension(m): Extension<ThemeManager>, u: CurrentUser) -> ApiResult<Json<Value>> {
    require_theme_admin(&u).await?;
    let t = editor_theme(&m).await?;
    store::discard_draft(&m.app.pool, &t.manifest.id).await?;
    Ok(Json(json!({"discarded": true})))
}

#[derive(Deserialize, Default)]
struct PublishBody {
    #[serde(default)]
    message: String,
}

async fn publish(Extension(m): Extension<ThemeManager>, u: CurrentUser, body: Option<Json<PublishBody>>) -> ApiResult<Json<Value>> {
    require_theme_admin(&u).await?;
    let t = editor_theme(&m).await?;
    let msg = body.map(|b| b.0.message).unwrap_or_default();
    let rev = store::publish(&m.app.pool, &t.manifest.id, &msg, Some(u.id)).await?;
    m.invalidate_all().await;
    m.app.events.emit("theme.published", json!({"theme": t.manifest.id, "revision": rev}));
    Ok(Json(json!({"published": true, "revision": rev})))
}

async fn list_revisions(Extension(m): Extension<ThemeManager>, u: CurrentUser) -> ApiResult<Json<Value>> {
    require_theme_admin(&u).await?;
    let t = editor_theme(&m).await?;
    let items = store::revisions(&m.app.pool, &t.manifest.id, 100).await?;
    Ok(Json(json!({"items": items})))
}

async fn restore(Extension(m): Extension<ThemeManager>, u: CurrentUser, AxPath(id): AxPath<Uuid>) -> ApiResult<Json<Value>> {
    require_theme_admin(&u).await?;
    let t = editor_theme(&m).await?;
    match store::restore_to_draft(&m.app.pool, &t.manifest.id, id).await? {
        Some(n) => Ok(Json(json!({"restored_to_draft": n}))),
        None => Err(Error::NotFound("revision not found".into())),
    }
}

#[derive(Deserialize)]
struct PreviewQ {
    #[serde(default)]
    path: Option<String>,
}

/// Convenience: same as GET <path>?preview=draft (for iframes pointing at the API origin).
async fn preview(Extension(m): Extension<ThemeManager>, u: CurrentUser, Query(q): Query<PreviewQ>) -> Response {
    if let Err(e) = require_theme_admin(&u).await {
        return e.into_response();
    }
    let mut query = HashMap::new();
    query.insert("preview".to_string(), "draft".to_string());
    m.serve(q.path.as_deref().unwrap_or("/"), &query, Some(u)).await
}

// ---------- assets ----------
fn safe_join(base: &Path, rel: &str) -> Option<PathBuf> {
    let rel = Path::new(rel);
    if rel.components().any(|c| !matches!(c, Component::Normal(_))) {
        return None;
    }
    Some(base.join(rel))
}

fn mime(p: &Path) -> &'static str {
    match p.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// /themes-assets/<theme>/<path>: served from `dist/` then `assets/`. Server bundles and
/// fields.json are never exposed.
async fn asset(Extension(m): Extension<ThemeManager>, AxPath((theme, path)): AxPath<(String, String)>) -> Response {
    let Some(t) = m.theme(&theme) else { return StatusCode::NOT_FOUND.into_response() };
    if path.starts_with("server/") || path == "fields.json" || path.starts_with('.') {
        return StatusCode::NOT_FOUND.into_response();
    }
    for base in [t.dist(), t.dir.join("assets")] {
        let Some(p) = safe_join(&base, &path) else { return StatusCode::NOT_FOUND.into_response() };
        if let Ok(bytes) = tokio::fs::read(&p).await {
            let cc = if path.starts_with("client/chunks/") { "public, max-age=31536000, immutable" } else { "public, max-age=3600" };
            return ([(header::CONTENT_TYPE, mime(&p)), (header::CACHE_CONTROL, cc)], bytes).into_response();
        }
    }
    StatusCode::NOT_FOUND.into_response()
}

// ---------- public ----------
fn parse_query(q: Option<&str>) -> HashMap<String, String> {
    q.unwrap_or("")
        .split('&')
        .filter(|s| !s.is_empty())
        .map(|kv| {
            let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
            (percent_decode(k), percent_decode(v))
        })
        .collect()
}

pub(crate) fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => {
                if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                    out.push(v);
                    i += 2;
                } else {
                    out.push(b'%');
                }
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

async fn public(Extension(m): Extension<ThemeManager>, method: axum::http::Method, OptionalUser(user): OptionalUser, uri: Uri) -> Response {
    if method != axum::http::Method::GET && method != axum::http::Method::HEAD {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    }
    let path = uri.path();
    const RESERVED: &[&str] = &["/api/", "/admin", "/media/", "/healthz"];
    if RESERVED.iter().any(|p| path.starts_with(p)) {
        return (StatusCode::NOT_FOUND, Json(json!({"error": {"code": "not_found", "message": "not found"}}))).into_response();
    }
    m.serve(path, &parse_query(uri.query()), user).await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn query_and_paths() {
        let q = parse_query(Some("a=1&b=hello%20world&preview=draft"));
        assert_eq!(q["b"], "hello world");
        assert_eq!(q["preview"], "draft");
        assert!(safe_join(Path::new("/x"), "../etc").is_none());
        assert!(safe_join(Path::new("/x"), "client/a.js").is_some());
        assert_eq!(percent_decode("%2"), "%2");
    }
}
