use axum::{
    extract::{Path, Query, State},
    routing::{get, post, put},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::auth::{self, CurrentUser, OptionalUser};
use crate::db::{self, Pool};
use crate::{audit, permissions, roles, settings, AppState, Error, Result};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/users", get(list_users).post(create_user))
        .route("/users/:id", get(get_user).put(update_user).delete(delete_user))
        .route("/users/:id/roles", put(set_user_roles))
        .route("/roles", get(list_roles).post(create_role))
        .route("/roles/:id", put(update_role).delete(delete_role))
        .route("/permissions", get(list_permissions))
        .route("/settings", get(get_settings).put(put_settings))
        .route("/settings/public", get(public_settings))
        .route("/audit-logs", get(audit_logs))
        .route("/jobs", get(list_jobs))
        .route("/jobs/:id/cancel", post(cancel_job))
}

#[derive(Deserialize)]
struct Page {
    limit: Option<i64>,
    offset: Option<i64>,
}

const USER_SEL: &str = "SELECT u.id, u.email, u.display_name, u.active, u.created_at FROM users u";

/// User rows as JSON, each with its `roles` (names, sorted).
async fn users_json(pool: &Pool, rows: &[db::Row]) -> Result<Vec<Value>> {
    let mut users = db::rows_to_json(rows, &[], &["active"]);
    if users.is_empty() {
        return Ok(users);
    }
    let ids: Vec<String> = users.iter().map(|v| v["id"].as_str().unwrap_or_default().to_string()).collect();
    let sql = format!(
        "SELECT ur.user_id, r.name FROM user_roles ur JOIN roles r ON r.id=ur.role_id WHERE ur.user_id IN ({}) ORDER BY r.name",
        db::placeholders(1, ids.len())
    );
    let mut q = sqlx::query_as(&sql);
    for id in &ids {
        q = q.bind(id.to_string());
    }
    let links: Vec<(String, String)> = q.fetch_all(pool).await?;
    for (user, id) in users.iter_mut().zip(&ids) {
        let names: Vec<&str> = links.iter().filter(|(uid, _)| uid == id).map(|(_, name)| name.as_str()).collect();
        user["roles"] = json!(names);
    }
    Ok(users)
}

async fn list_users(State(st): State<AppState>, u: CurrentUser, Query(p): Query<Page>) -> Result<Json<Value>> {
    u.require("users.read")?;
    let rows = sqlx::query(&format!("{USER_SEL} ORDER BY u.created_at LIMIT $1 OFFSET $2"))
        .bind(p.limit.unwrap_or(50).clamp(1, 200))
        .bind(p.offset.unwrap_or(0).max(0))
        .fetch_all(&st.pool)
        .await?;
    Ok(Json(Value::Array(users_json(&st.pool, &rows).await?)))
}

async fn get_user(State(st): State<AppState>, u: CurrentUser, Path(id): Path<Uuid>) -> Result<Json<Value>> {
    if u.id != id {
        u.require("users.read")?;
    }
    let rows = sqlx::query(&format!("{USER_SEL} WHERE u.id=$1")).bind(id.to_string()).fetch_all(&st.pool).await?;
    users_json(&st.pool, &rows).await?.pop().map(Json).ok_or_else(|| Error::NotFound("user".into()))
}

#[derive(Deserialize)]
struct NewUser {
    email: String,
    password: String,
    display_name: Option<String>,
    roles: Option<Vec<String>>,
}

async fn create_user(State(st): State<AppState>, u: CurrentUser, Json(b): Json<NewUser>) -> Result<Json<Value>> {
    u.require("users.write")?;
    super::auth_routes::validate_credentials(&b.email, &b.password)?;
    let hash = auth::hash_password(&b.password).await?;
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO users (id, email, display_name, password_hash, created_at, updated_at) VALUES ($1,$2,$3,$4,$5,$5)")
        .bind(id.to_string())
        .bind(b.email.trim())
        .bind(b.display_name.clone().unwrap_or_default())
        .bind(hash)
        .bind(db::now())
        .execute(&st.pool)
        .await?;
    for r in b.roles.unwrap_or_default() {
        roles::assign(&st.pool, id, &r).await?;
    }
    audit::log(&st.pool, Some(u.id), "user.created", "user", Some(&id.to_string()), json!({"email": b.email})).await;
    get_user(State(st), u, Path(id)).await
}

#[derive(Deserialize)]
struct UserPatch {
    email: Option<String>,
    display_name: Option<String>,
    active: Option<bool>,
    password: Option<String>,
}

async fn update_user(State(st): State<AppState>, u: CurrentUser, Path(id): Path<Uuid>, Json(b): Json<UserPatch>) -> Result<Json<Value>> {
    let own = u.id == id;
    if !own {
        u.require("users.write")?;
    }
    if (b.active.is_some() || b.email.is_some()) && !u.can("users.write") {
        return Err(Error::Forbidden("missing permission users.write".into()));
    }
    let hash = match &b.password {
        Some(p) => {
            super::auth_routes::validate_credentials("a@b", p)?;
            Some(auth::hash_password(p).await?)
        }
        None => None,
    };
    let r = sqlx::query(
        "UPDATE users SET email=COALESCE($2,email), display_name=COALESCE($3,display_name), active=COALESCE($4,active),
           password_hash=COALESCE($5,password_hash), updated_at=$6 WHERE id=$1",
    )
    .bind(id.to_string())
    .bind(b.email.as_deref())
    .bind(b.display_name.as_deref())
    .bind(b.active.map(db::flag))
    .bind(hash)
    .bind(db::now())
    .execute(&st.pool)
    .await?;
    if r.rows_affected() == 0 {
        return Err(Error::NotFound("user".into()));
    }
    if b.active == Some(false) {
        sqlx::query("DELETE FROM sessions WHERE user_id=$1").bind(id.to_string()).execute(&st.pool).await?;
    }
    audit::log(&st.pool, Some(u.id), "user.updated", "user", Some(&id.to_string()), json!({})).await;
    get_user(State(st), u, Path(id)).await
}

async fn delete_user(State(st): State<AppState>, u: CurrentUser, Path(id): Path<Uuid>) -> Result<Json<Value>> {
    u.require("users.write")?;
    if u.id == id {
        return Err(Error::BadRequest("cannot delete yourself".into()));
    }
    sqlx::query("DELETE FROM users WHERE id=$1").bind(id.to_string()).execute(&st.pool).await?;
    audit::log(&st.pool, Some(u.id), "user.deleted", "user", Some(&id.to_string()), json!({})).await;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
struct RoleNames {
    roles: Vec<String>,
}

async fn set_user_roles(State(st): State<AppState>, u: CurrentUser, Path(id): Path<Uuid>, Json(b): Json<RoleNames>) -> Result<Json<Value>> {
    u.require("roles.manage")?;
    if u.id == id && !b.roles.iter().any(|r| r == "administrator") && u.roles.iter().any(|r| r == "administrator") {
        return Err(Error::BadRequest("cannot remove your own administrator role".into()));
    }
    let mut tx = db::begin(&st.pool).await?;
    sqlx::query("DELETE FROM user_roles WHERE user_id=$1").bind(id.to_string()).execute(&mut *tx).await?;
    for r in &b.roles {
        let res = sqlx::query("INSERT INTO user_roles (user_id, role_id) SELECT $1, id FROM roles WHERE name=$2")
            .bind(id.to_string())
            .bind(r)
            .execute(&mut *tx)
            .await?;
        if res.rows_affected() == 0 {
            return Err(Error::BadRequest(format!("unknown role '{r}'")));
        }
    }
    tx.commit().await?;
    audit::log(&st.pool, Some(u.id), "user.roles_set", "user", Some(&id.to_string()), json!({"roles": b.roles})).await;
    get_user(State(st), u, Path(id)).await
}

async fn list_roles(State(st): State<AppState>, u: CurrentUser) -> Result<Json<Value>> {
    u.require("roles.manage")?;
    Ok(Json(Value::Array(roles::list(&st.pool).await?)))
}

#[derive(Deserialize)]
struct RoleBody {
    name: Option<String>,
    description: Option<String>,
    permissions: Option<Vec<String>>,
}

async fn create_role(State(st): State<AppState>, u: CurrentUser, Json(b): Json<RoleBody>) -> Result<Json<Value>> {
    u.require("roles.manage")?;
    let name = b.name.ok_or_else(|| Error::BadRequest("name required".into()))?;
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO roles (id, name, description, created_at) VALUES ($1,$2,$3,$4)")
        .bind(id.to_string())
        .bind(&name)
        .bind(b.description.unwrap_or_default())
        .bind(db::now())
        .execute(&st.pool)
        .await?;
    let perms = b.permissions.unwrap_or_default();
    let refs: Vec<&str> = perms.iter().map(|s| s.as_str()).collect();
    roles::grant(&st.pool, &name, &refs).await?;
    audit::log(&st.pool, Some(u.id), "role.created", "role", Some(&id.to_string()), json!({"name": name})).await;
    Ok(Json(json!({"id": id, "name": name})))
}

async fn update_role(State(st): State<AppState>, u: CurrentUser, Path(id): Path<Uuid>, Json(b): Json<RoleBody>) -> Result<Json<Value>> {
    u.require("roles.manage")?;
    let (name,): (String,) = sqlx::query_as("SELECT name FROM roles WHERE id=$1").bind(id.to_string()).fetch_one(&st.pool).await?;
    if name == "administrator" {
        return Err(Error::BadRequest("the administrator role cannot be modified".into()));
    }
    if let Some(d) = &b.description {
        sqlx::query("UPDATE roles SET description=$2 WHERE id=$1").bind(id.to_string()).bind(d).execute(&st.pool).await?;
    }
    if let Some(perms) = &b.permissions {
        let mut tx = db::begin(&st.pool).await?;
        sqlx::query("DELETE FROM role_permissions WHERE role_id=$1").bind(id.to_string()).execute(&mut *tx).await?;
        for p in perms {
            sqlx::query("INSERT INTO role_permissions (role_id, permission_id) SELECT $1, id FROM permissions WHERE name=$2")
                .bind(id.to_string())
                .bind(p)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
    }
    audit::log(&st.pool, Some(u.id), "role.updated", "role", Some(&id.to_string()), json!({"permissions": b.permissions})).await;
    Ok(Json(json!({"ok": true})))
}

async fn delete_role(State(st): State<AppState>, u: CurrentUser, Path(id): Path<Uuid>) -> Result<Json<Value>> {
    u.require("roles.manage")?;
    let r = sqlx::query("DELETE FROM roles WHERE id=$1 AND system = 0").bind(id.to_string()).execute(&st.pool).await?;
    if r.rows_affected() == 0 {
        return Err(Error::BadRequest("role not found or is a system role".into()));
    }
    audit::log(&st.pool, Some(u.id), "role.deleted", "role", Some(&id.to_string()), json!({})).await;
    Ok(Json(json!({"ok": true})))
}

async fn list_permissions(State(st): State<AppState>, u: CurrentUser) -> Result<Json<Value>> {
    u.require("roles.manage")?;
    Ok(Json(Value::Array(permissions::list(&st.pool).await?)))
}

async fn get_settings(State(st): State<AppState>, u: CurrentUser) -> Result<Json<Value>> {
    u.require("settings.read")?;
    Ok(Json(settings::all(&st.pool, None).await?))
}

/// Settings under `site.` are public (used by themes / login pages).
async fn public_settings(State(st): State<AppState>, _u: OptionalUser) -> Result<Json<Value>> {
    Ok(Json(settings::all(&st.pool, Some("site.")).await?))
}

async fn put_settings(State(st): State<AppState>, u: CurrentUser, Json(b): Json<Value>) -> Result<Json<Value>> {
    u.require("settings.write")?;
    let obj = b.as_object().ok_or_else(|| Error::BadRequest("body must be an object of key/value pairs".into()))?;
    for (k, v) in obj {
        settings::set(&st.pool, k, v).await?;
    }
    audit::log(&st.pool, Some(u.id), "settings.updated", "settings", None, json!({"keys": obj.keys().collect::<Vec<_>>()})).await;
    st.events.emit("settings.updated", b.clone());
    Ok(Json(settings::all(&st.pool, None).await?))
}

#[derive(Deserialize)]
struct AuditQuery {
    limit: Option<i64>,
    offset: Option<i64>,
    action: Option<String>,
}

async fn audit_logs(State(st): State<AppState>, u: CurrentUser, Query(q): Query<AuditQuery>) -> Result<Json<Value>> {
    u.require("audit.read")?;
    const SEL: &str = "SELECT a.id, a.user_id, u.email AS user_email, a.action, a.entity, a.entity_id, a.details, a.created_at
         FROM audit_logs a LEFT JOIN users u ON u.id=a.user_id";
    const ORDER: &str = "ORDER BY a.created_at DESC, a.id DESC";
    let (limit, offset) = (q.limit.unwrap_or(100).clamp(1, 500), q.offset.unwrap_or(0).max(0));
    let rows = match q.action.as_deref() {
        Some(action) => {
            sqlx::query(&format!("{SEL} WHERE a.action LIKE $1 {ORDER} LIMIT $2 OFFSET $3"))
                .bind(format!("{action}%"))
                .bind(limit)
                .bind(offset)
                .fetch_all(&st.pool)
                .await?
        }
        None => sqlx::query(&format!("{SEL} {ORDER} LIMIT $1 OFFSET $2")).bind(limit).bind(offset).fetch_all(&st.pool).await?,
    };
    Ok(Json(Value::Array(db::rows_to_json(&rows, &["details"], &[]))))
}

async fn list_jobs(State(st): State<AppState>, u: CurrentUser, Query(p): Query<Page>) -> Result<Json<Value>> {
    u.require("jobs.manage")?;
    let rows = sqlx::query(
        "SELECT id, kind, plugin_id, status, run_at, attempts, max_attempts, last_error, created_at, finished_at
         FROM jobs ORDER BY created_at DESC LIMIT $1 OFFSET $2",
    )
    .bind(p.limit.unwrap_or(100).clamp(1, 500))
    .bind(p.offset.unwrap_or(0).max(0))
    .fetch_all(&st.pool)
    .await?;
    Ok(Json(Value::Array(db::rows_to_json(&rows, &[], &[]))))
}

async fn cancel_job(State(st): State<AppState>, u: CurrentUser, Path(id): Path<Uuid>) -> Result<Json<Value>> {
    u.require("jobs.manage")?;
    Ok(Json(json!({"cancelled": crate::jobs::cancel(&st.pool, id).await?})))
}
