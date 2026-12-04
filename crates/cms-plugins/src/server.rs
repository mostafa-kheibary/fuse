//! HTTP surface: plugin routes at `/api/p/<plugin_id>/...`, plugin admin API and admin registry.
use crate::manager::PluginManager;
use axum::body::Body;
use axum::extract::{DefaultBodyLimit, FromRequestParts, Multipart, Path, Query, Request, State};
use axum::http::{header, HeaderName, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, get, post};
use axum::{Extension, Json, Router};
use cms_core::auth::{CurrentUser, OptionalUser};
use cms_core::{archive, audit, AppState, Error};
use serde_json::{json, Map, Value};
use std::collections::HashMap;

impl PluginManager {
    /// Router (state already applied) serving plugin routes, `/api/v1/plugins*` and `/api/v1/admin/registry`.
    pub fn router(&self) -> Router {
        let state = self.inner.state.clone();
        Router::new()
            .route("/api/p/*rest", any(plugin_route))
            .route("/api/v1/plugins", get(list_plugins))
            .route("/api/v1/plugins/rescan", post(rescan))
            .route("/api/v1/plugins/install", post(install).layer(DefaultBodyLimit::max(archive::MAX_UPLOAD_BYTES + 1024 * 1024)))
            .route("/api/v1/plugins/:id", get(get_plugin))
            .route("/api/v1/plugins/:id/activate", post(activate))
            .route("/api/v1/plugins/:id/deactivate", post(deactivate))
            .route("/api/v1/plugins/:id/uninstall", post(uninstall))
            .route("/api/v1/admin/registry", get(admin_registry))
            .layer(Extension(self.clone()))
            .with_state(state)
    }
}

type ApiResult<T> = Result<T, Error>;

async fn list_plugins(user: CurrentUser, Extension(m): Extension<PluginManager>) -> ApiResult<Json<Value>> {
    user.require("plugins.manage")?;
    Ok(Json(json!({ "plugins": m.list() })))
}

async fn get_plugin(user: CurrentUser, Path(id): Path<String>, Extension(m): Extension<PluginManager>) -> ApiResult<Json<Value>> {
    user.require("plugins.manage")?;
    m.get(&id).map(Json).ok_or_else(|| Error::NotFound(format!("plugin '{id}'")))
}

async fn rescan(user: CurrentUser, Extension(m): Extension<PluginManager>) -> ApiResult<Json<Value>> {
    user.require("plugins.manage")?;
    m.discover().await.map_err(|e| Error::Internal(e.to_string()))?;
    Ok(Json(json!({ "plugins": m.list() })))
}

/// Upload a plugin archive (multipart field `file`). Same shape as GET /plugins/:id plus `upgraded`.
async fn install(user: CurrentUser, State(state): State<AppState>, Extension(m): Extension<PluginManager>, mp: Multipart) -> ApiResult<Json<Value>> {
    user.require("plugins.manage")?;
    let (name, bytes) = archive::read_upload(mp).await?;
    let (manifest, upgraded) = m.install_archive(bytes, name).await?;
    let id = manifest.id;
    let action = if upgraded { "plugin.upgraded" } else { "plugin.installed" };
    audit::log(&state.pool, Some(user.id), action, "plugin", Some(&id), json!({ "version": manifest.version })).await;
    state.events.emit("plugin.installed", json!({ "id": id, "version": manifest.version, "upgraded": upgraded }));
    let mut v = m.get(&id).unwrap_or_else(|| json!({ "id": id }));
    v["upgraded"] = json!(upgraded);
    Ok(Json(v))
}

async fn activate(
    user: CurrentUser,
    Path(id): Path<String>,
    Extension(m): Extension<PluginManager>,
    body: axum::body::Bytes,
) -> ApiResult<Json<Value>> {
    user.require("plugins.manage")?;
    if m.get(&id).is_none() {
        return Err(Error::NotFound(format!("plugin '{id}'")));
    }
    let grant = serde_json::from_slice::<Value>(&body)
        .ok()
        .and_then(|b| b.get("grant").and_then(|g| g.as_array().cloned()))
        .map(|a| a.into_iter().filter_map(|x| x.as_str().map(String::from)).collect::<Vec<_>>());
    m.activate(&id, grant).await.map_err(|e| Error::BadRequest(format!("activation failed: {e}")))?;
    Ok(Json(m.get(&id).unwrap_or(Value::Null)))
}

async fn deactivate(user: CurrentUser, Path(id): Path<String>, Extension(m): Extension<PluginManager>) -> ApiResult<Json<Value>> {
    user.require("plugins.manage")?;
    if m.get(&id).is_none() {
        return Err(Error::NotFound(format!("plugin '{id}'")));
    }
    m.deactivate(&id).await.map_err(|e| Error::BadRequest(e.to_string()))?;
    Ok(Json(m.get(&id).unwrap_or(Value::Null)))
}

/// Remove the plugin's files and state; its data tables and settings are dropped only with `?purge=1`.
async fn uninstall(
    user: CurrentUser,
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<HashMap<String, String>>,
    Extension(m): Extension<PluginManager>,
) -> ApiResult<Json<Value>> {
    user.require("plugins.manage")?;
    if m.get(&id).is_none() {
        return Err(Error::NotFound(format!("plugin '{id}'")));
    }
    let purge = matches!(q.get("purge").map(|s| s.as_str()), Some("1" | "true"));
    m.uninstall(&id, purge).await.map_err(|e| Error::BadRequest(e.to_string()))?;
    audit::log(&state.pool, Some(user.id), "plugin.uninstalled", "plugin", Some(&id), json!({ "purged": purge })).await;
    Ok(Json(json!({ "id": id, "uninstalled": true, "purged": purge })))
}

/// Registered navigation/pages/widgets, filtered to what the current user may see.
async fn admin_registry(user: CurrentUser, Extension(m): Extension<PluginManager>) -> ApiResult<Json<Value>> {
    user.require("admin.access")?;
    let mut reg = m.admin_registry();
    let allowed = |v: &Value| v.get("permission").and_then(|p| p.as_str()).map(|p| user.can(p)).unwrap_or(true);
    for key in ["navigation", "nav", "pages", "widgets", "components"] {
        if let Some(a) = reg.get_mut(key).and_then(|a| a.as_array_mut()) {
            a.retain(|v| allowed(v));
        }
    }
    Ok(Json(reg))
}

// ------------------------------------------------------------------ plugin routes

/// Match `/products/:id` or `/files/*rest` against a request path. Returns params and a specificity score.
pub fn match_route(pattern: &str, path: &str) -> Option<(HashMap<String, String>, usize)> {
    let pat: Vec<&str> = pattern.trim_matches('/').split('/').filter(|s| !s.is_empty()).collect();
    let seg: Vec<&str> = path.trim_matches('/').split('/').filter(|s| !s.is_empty()).collect();
    let mut params = HashMap::new();
    let mut score = 0;
    for (i, p) in pat.iter().enumerate() {
        if let Some(name) = p.strip_prefix('*') {
            params.insert(if name.is_empty() { "wildcard".into() } else { name.to_string() }, seg[i.min(seg.len())..].join("/"));
            return Some((params, score));
        }
        let s = seg.get(i)?;
        if let Some(name) = p.strip_prefix(':') {
            params.insert(name.to_string(), (*s).to_string());
            score += 1;
        } else if p != s {
            return None;
        } else {
            score += 3;
        }
    }
    if pat.len() == seg.len() { Some((params, score)) } else { None }
}

fn error_response(status: StatusCode, code: &str, msg: &str) -> Response {
    (status, Json(json!({ "error": { "code": code, "message": msg } }))).into_response()
}

async fn plugin_route(Extension(m): Extension<PluginManager>, axum::extract::State(state): axum::extract::State<AppState>, req: Request) -> Response {
    let (mut parts, body) = req.into_parts();
    let full = parts.uri.path().to_string();
    let rest = full.strip_prefix("/api/p/").unwrap_or("");
    let (plugin_id, sub) = match rest.split_once('/') {
        Some((a, b)) => (a.to_string(), format!("/{b}")),
        None => (rest.to_string(), "/".to_string()),
    };
    let Some((rt, health)) = m.runtime_for(&plugin_id) else {
        return error_response(StatusCode::NOT_FOUND, "not_found", "plugin not found or not active");
    };
    let method = parts.method.as_str().to_string();
    // Best matching route: most specific first, then registration order (deterministic).
    let mut best: Option<(usize, HashMap<String, String>, crate::runtime::RouteDef)> = None;
    for r in rt.registry().routes {
        if r.method != method {
            continue;
        }
        if let Some((params, score)) = match_route(&r.path, &sub) {
            if best.as_ref().map(|b| score > b.0).unwrap_or(true) {
                best = Some((score, params, r));
            }
        }
    }
    let Some((_, params, route)) = best else {
        return error_response(StatusCode::NOT_FOUND, "not_found", "no such route");
    };

    // Authentication / authorization are enforced by the platform before Lua runs.
    let user = match OptionalUser::from_request_parts(&mut parts, &state).await {
        Ok(OptionalUser(u)) => u,
        Err(e) => return e.into_response(),
    };
    if route.permission.is_some() || route.auth {
        let Some(u) = &user else { return Error::Unauthorized.into_response() };
        if let Some(p) = &route.permission {
            if !u.can(p) {
                return Error::Forbidden(format!("missing permission {p}")).into_response();
            }
        }
    }

    let bytes = match axum::body::to_bytes(body, 2 * 1024 * 1024).await {
        Ok(b) => b,
        Err(_) => return error_response(StatusCode::PAYLOAD_TOO_LARGE, "payload_too_large", "request body too large"),
    };
    let ctype = parts.headers.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    let raw = String::from_utf8_lossy(&bytes).to_string();
    let body_val = if bytes.is_empty() {
        Value::Null
    } else if ctype.contains("json") {
        match serde_json::from_slice::<Value>(&bytes) {
            Ok(v) => v,
            Err(e) => return error_response(StatusCode::BAD_REQUEST, "bad_request", &format!("invalid JSON body: {e}")),
        }
    } else {
        Value::String(raw.clone())
    };
    let mut query = Map::new();
    if let Some(q) = parts.uri.query() {
        if let Ok(u) = reqwest::Url::parse(&format!("http://x/?{q}")) {
            for (k, v) in u.query_pairs() {
                query.insert(k.to_string(), Value::String(v.to_string()));
            }
        }
    }
    let mut headers = Map::new();
    for (k, v) in parts.headers.iter() {
        if matches!(k.as_str(), "cookie" | "authorization") {
            continue;
        }
        if let Ok(s) = v.to_str() {
            headers.insert(k.as_str().to_string(), Value::String(s.to_string()));
        }
    }
    let user_json = user.as_ref().map(|u| {
        let mut perms: Vec<&String> = u.permissions.iter().collect();
        perms.sort();
        json!({ "id": u.id, "email": u.email, "display_name": u.display_name, "roles": u.roles, "permissions": perms })
    });
    let req_json = json!({
        "method": method, "path": sub, "params": params, "query": query, "headers": headers,
        "body": body_val, "raw_body": raw, "user": user_json, "plugin_id": plugin_id,
    });

    let handler_id = route.handler_id.clone();
    let rt2 = rt.clone();
    let res = tokio::task::spawn_blocking(move || rt2.call_route(&handler_id, req_json)).await;
    match res {
        Ok(Ok(v)) => {
            health.lock().unwrap().ok();
            to_response(v)
        }
        Ok(Err(e)) => {
            tracing::warn!(plugin = %plugin_id, route = %route.path, error = %e, "plugin route failed");
            health.lock().unwrap().err(&format!("{} {}: {e}", method, route.path));
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "plugin_error", "plugin error")
        }
        Err(e) => {
            tracing::error!(plugin = %plugin_id, error = %e, "plugin route panicked");
            health.lock().unwrap().err(&format!("panic: {e}"));
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "plugin_error", "plugin error")
        }
    }
}

/// Convert a handler's return value into an HTTP response.
pub fn to_response(v: Value) -> Response {
    let is_resp = v.get("__fuse_response").and_then(|b| b.as_bool()).unwrap_or(false);
    if !is_resp {
        return match v {
            Value::Null => StatusCode::NO_CONTENT.into_response(),
            other => Json(other).into_response(),
        };
    }
    let status = v.get("status").and_then(|s| s.as_u64()).and_then(|s| StatusCode::from_u16(s as u16).ok()).unwrap_or(StatusCode::OK);
    let kind = v.get("kind").and_then(|k| k.as_str()).unwrap_or("json");
    let body = v.get("body").cloned().unwrap_or(Value::Null);
    let (ctype, bytes) = match kind {
        "text" => ("text/plain; charset=utf-8", body.as_str().unwrap_or("").to_string()),
        "html" => ("text/html; charset=utf-8", body.as_str().unwrap_or("").to_string()),
        "empty" => ("", String::new()),
        _ => ("application/json", body.to_string()),
    };
    let mut resp = Response::new(Body::from(bytes));
    *resp.status_mut() = status;
    if !ctype.is_empty() {
        resp.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static(ctype));
    }
    if let Some(h) = v.get("headers").and_then(|h| h.as_object()) {
        for (k, val) in h {
            if let (Ok(n), Some(Ok(hv))) = (HeaderName::from_bytes(k.as_bytes()), val.as_str().map(HeaderValue::from_str)) {
                // Plugins must not set cookies or hop-by-hop headers.
                if !matches!(n.as_str(), "set-cookie" | "content-length" | "transfer-encoding" | "connection") {
                    resp.headers_mut().insert(n, hv);
                }
            }
        }
    }
    resp
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn route_matching() {
        let (p, _) = match_route("/products/:id", "/products/42").unwrap();
        assert_eq!(p["id"], "42");
        assert!(match_route("/products/:id", "/products").is_none());
        assert!(match_route("/products", "/products/1").is_none());
        let (p, _) = match_route("/files/*path", "/files/a/b.txt").unwrap();
        assert_eq!(p["path"], "a/b.txt");
        assert!(match_route("/", "/").is_some());
        let (_, s1) = match_route("/products/new", "/products/new").unwrap();
        let (_, s2) = match_route("/products/:id", "/products/new").unwrap();
        assert!(s1 > s2);
    }
    #[test]
    fn response_conversion() {
        assert_eq!(to_response(Value::Null).status(), StatusCode::NO_CONTENT);
        let r = to_response(json!({"__fuse_response":true,"kind":"json","status":201,"body":{"a":1}}));
        assert_eq!(r.status(), StatusCode::CREATED);
    }
}
