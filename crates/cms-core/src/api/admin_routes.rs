use axum::{
    extract::{Path, Query, State},
    routing::{get, post, put},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::auth::{self, CurrentUser, OptionalUser};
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

const USER_SEL: &str = "SELECT jsonb_build_object('id',u.id,'email',u.email,'display_name',u.display_name,'active',u.active,
  'created_at',u.created_at,'roles',COALESCE((SELECT jsonb_agg(r.name ORDER BY r.name) FROM user_roles ur JOIN roles r ON r.id=ur.role_id WHERE ur.user_id=u.id),'[]'::jsonb)) FROM users u";

async fn list_users(State(st): State<AppState>, u: CurrentUser, Query(p): Query<Page>) -> Result<Json<Value>> {
    u.require("users.read")?;
    let rows: Vec<(Value,)> = sqlx::query_as(&format!("{USER_SEL} ORDER BY u.created_at LIMIT $1 OFFSET $2"))
        .bind(p.limit.unwrap_or(50).clamp(1, 200))
        .bind(p.offset.unwrap_or(0).max(0))
        .fetch_all(&st.pool)
        .await?;
    Ok(Json(Value::Array(rows.into_iter().map(|r| r.0).collect())))
}

async fn get_user(State(st): State<AppState>, u: CurrentUser, Path(id): Path<Uuid>) -> Result<Json<Value>> {
    if u.id != id {
        u.require("users.read")?;
    }
    let r: Option<(Value,)> = sqlx::query_as(&format!("{USER_SEL} WHERE u.id=$1")).bind(id).fetch_optional(&st.pool).await?;
    r.map(|r| Json(r.0)).ok_or_else(|| Error::NotFound("user".into()))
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
    let (id,): (Uuid,) = sqlx::query_as("INSERT INTO users (email, display_name, password_hash) VALUES ($1,$2,$3) RETURNING id")
        .bind(b.email.trim())
        .bind(b.display_name.clone().unwrap_or_default())
        .bind(hash)
        .fetch_one(&st.pool)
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
           password_hash=COALESCE($5,password_hash), updated_at=now() WHERE id=$1",
    )
    .bind(id)
    .bind(b.email.as_deref())
    .bind(b.display_name.as_deref())
    .bind(b.active)
    .bind(hash)
    .execute(&st.pool)
    .await?;
    if r.rows_affected() == 0 {
        return Err(Error::NotFound("user".into()));
    }
    if b.active == Some(false) {
        sqlx::query("DELETE FROM sessions WHERE user_id=$1").bind(id).execute(&st.pool).await?;
    }
    audit::log(&st.pool, Some(u.id), "user.updated", "user", Some(&id.to_string()), json!({})).await;
    get_user(State(st), u, Path(id)).await
}

async fn delete_user(State(st): State<AppState>, u: CurrentUser, Path(id): Path<Uuid>) -> Result<Json<Value>> {
    u.require("users.write")?;
    if u.id == id {
        return Err(Error::BadRequest("cannot delete yourself".into()));
    }
    sqlx::query("DELETE FROM users WHERE id=$1").bind(id).execute(&st.pool).await?;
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
    let mut tx = st.pool.begin().await?;
    sqlx::query("DELETE FROM user_roles WHERE user_id=$1").bind(id).execute(&mut *tx).await?;
    for r in &b.roles {
        let res = sqlx::query("INSERT INTO user_roles (user_id, role_id) SELECT $1, id FROM roles WHERE name=$2")
            .bind(id)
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
    let (id,): (Uuid,) = sqlx::query_as("INSERT INTO roles (name, description) VALUES ($1,$2) RETURNING id")
        .bind(&name)
        .bind(b.description.unwrap_or_default())
        .fetch_one(&st.pool)
        .await?;
    let perms = b.permissions.unwrap_or_default();
    let refs: Vec<&str> = perms.iter().map(|s| s.as_str()).collect();
    roles::grant(&st.pool, &name, &refs).await?;
    audit::log(&st.pool, Some(u.id), "role.created", "role", Some(&id.to_string()), json!({"name": name})).await;
    Ok(Json(json!({"id": id, "name": name})))
}

async fn update_role(State(st): State<AppState>, u: CurrentUser, Path(id): Path<Uuid>, Json(b): Json<RoleBody>) -> Result<Json<Value>> {
    u.require("roles.manage")?;
    let (name,): (String,) = sqlx::query_as("SELECT name FROM roles WHERE id=$1").bind(id).fetch_one(&st.pool).await?;
    if name == "administrator" {
        return Err(Error::BadRequest("the administrator role cannot be modified".into()));
    }
    if let Some(d) = &b.description {
        sqlx::query("UPDATE roles SET description=$2 WHERE id=$1").bind(id).bind(d).execute(&st.pool).await?;
    }
    if let Some(perms) = &b.permissions {
        let mut tx = st.pool.begin().await?;
        sqlx::query("DELETE FROM role_permissions WHERE role_id=$1").bind(id).execute(&mut *tx).await?;
        for p in perms {
            sqlx::query("INSERT INTO role_permissions (role_id, permission_id) SELECT $1, id FROM permissions WHERE name=$2")
                .bind(id)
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
    let r = sqlx::query("DELETE FROM roles WHERE id=$1 AND NOT system").bind(id).execute(&st.pool).await?;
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
    let rows: Vec<(Value,)> = sqlx::query_as(
        "SELECT jsonb_build_object('id',a.id,'user_id',a.user_id,'user_email',u.email,'action',a.action,'entity',a.entity,
           'entity_id',a.entity_id,'details',a.details,'created_at',a.created_at)
         FROM audit_logs a LEFT JOIN users u ON u.id=a.user_id
         WHERE ($1::text IS NULL OR a.action LIKE $1 || '%') ORDER BY a.id DESC LIMIT $2 OFFSET $3",
    )
    .bind(q.action.as_deref())
    .bind(q.limit.unwrap_or(100).clamp(1, 500))
    .bind(q.offset.unwrap_or(0).max(0))
    .fetch_all(&st.pool)
    .await?;
    Ok(Json(Value::Array(rows.into_iter().map(|r| r.0).collect())))
}

async fn list_jobs(State(st): State<AppState>, u: CurrentUser, Query(p): Query<Page>) -> Result<Json<Value>> {
    u.require("jobs.manage")?;
    let rows: Vec<(Value,)> = sqlx::query_as(
        "SELECT jsonb_build_object('id',id,'kind',kind,'plugin_id',plugin_id,'status',status,'run_at',run_at,'attempts',attempts,
           'max_attempts',max_attempts,'last_error',last_error,'created_at',created_at,'finished_at',finished_at)
         FROM jobs ORDER BY created_at DESC LIMIT $1 OFFSET $2",
    )
    .bind(p.limit.unwrap_or(100).clamp(1, 500))
    .bind(p.offset.unwrap_or(0).max(0))
    .fetch_all(&st.pool)
    .await?;
    Ok(Json(Value::Array(rows.into_iter().map(|r| r.0).collect())))
}

async fn cancel_job(State(st): State<AppState>, u: CurrentUser, Path(id): Path<Uuid>) -> Result<Json<Value>> {
    u.require("jobs.manage")?;
    Ok(Json(json!({"cancelled": crate::jobs::cancel(&st.pool, id).await?})))
}
