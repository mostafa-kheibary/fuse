use axum::{extract::State, http::{header, HeaderMap}, routing::{get, post}, Json, Router};
use axum_extra::extract::cookie::CookieJar;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::auth::{self, CurrentUser, OptionalUser};
use crate::db;
use crate::{audit, roles, settings, AppState, Error, Result};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/auth/login", post(login))
        .route("/auth/logout", post(logout))
        .route("/auth/me", get(me))
        .route("/auth/register", post(register))
        .route("/auth/password", post(change_password))
}

#[derive(Deserialize)]
struct Login {
    email: String,
    password: String,
}

fn user_json(u: &CurrentUser) -> Value {
    let mut perms: Vec<&String> = u.permissions.iter().collect();
    perms.sort();
    json!({"id":u.id,"email":u.email,"display_name":u.display_name,"roles":u.roles,"permissions":perms})
}

async fn login(State(st): State<AppState>, jar: CookieJar, headers: HeaderMap, Json(b): Json<Login>) -> Result<(CookieJar, Json<Value>)> {
    let row: Option<(String, String, String, String, i64)> =
        sqlx::query_as("SELECT id, email, display_name, password_hash, active FROM users WHERE lower(email)=lower($1)")
            .bind(b.email.trim())
            .fetch_optional(&st.pool)
            .await?;
    // Always verify something to keep timing similar for unknown users.
    let dummy = "$argon2id$v=19$m=19456,t=2,p=1$c29tZXNhbHRzb21lc2FsdA$Zm9vYmFyYmF6cXV4Zm9vYmFyYmF6cXV4Zm9vYmFyYmE";
    let (ok, found) = match &row {
        Some((_, _, _, h, active)) => (auth::verify_password(&b.password, h).await && *active != 0, true),
        None => {
            auth::verify_password(&b.password, dummy).await;
            (false, false)
        }
    };
    if !ok {
        audit::log(&st.pool, None, "auth.login_failed", "user", None, json!({"email": b.email, "known": found})).await;
        return Err(Error::Unauthorized);
    }
    let (id, email, name, _, _) = row.unwrap();
    let id = db::uuid(&id)?;
    let ua = headers.get(header::USER_AGENT).and_then(|v| v.to_str().ok());
    let token = auth::create_session(&st.pool, id, st.config.session_ttl_hours, ua).await?;
    let user = auth::load_user(&st.pool, id, email, name).await?;
    audit::log(&st.pool, Some(id), "auth.login", "user", Some(&id.to_string()), json!({})).await;
    st.events.emit("user.login", json!({"id": id, "email": user.email}));
    Ok((jar.add(auth::session_cookie(&st, token.clone())), Json(json!({"user": user_json(&user), "token": token}))))
}

async fn logout(State(st): State<AppState>, jar: CookieJar) -> Result<(CookieJar, Json<Value>)> {
    if let Some(c) = jar.get(auth::SESSION_COOKIE) {
        auth::destroy_session(&st.pool, c.value()).await?;
    }
    Ok((jar.add(auth::clear_cookie()), Json(json!({"ok": true}))))
}

async fn me(OptionalUser(u): OptionalUser) -> Result<Json<Value>> {
    match u {
        Some(u) => Ok(Json(user_json(&u))),
        None => Err(Error::Unauthorized),
    }
}

#[derive(Deserialize)]
struct Register {
    email: String,
    password: String,
    display_name: Option<String>,
}

pub(crate) fn validate_credentials(email: &str, password: &str) -> Result<()> {
    if !email.contains('@') || email.len() > 254 || email.contains(' ') {
        return Err(Error::BadRequest("invalid email".into()));
    }
    if password.len() < 8 {
        return Err(Error::BadRequest("password must be at least 8 characters".into()));
    }
    Ok(())
}

async fn register(State(st): State<AppState>, jar: CookieJar, Json(b): Json<Register>) -> Result<(CookieJar, Json<Value>)> {
    validate_credentials(&b.email, &b.password)?;
    let hash = auth::hash_password(&b.password).await?;
    // The first user ever becomes administrator; afterwards registration must be enabled.
    let mut tx = db::begin(&st.pool).await?;
    let (count,): (i64,) = sqlx::query_as("SELECT count(*) FROM users").fetch_one(&mut *tx).await?;
    let first = count == 0;
    if !first {
        let allowed = settings::get(&st.pool, "auth.allow_registration").await?.and_then(|v| v.as_bool()).unwrap_or(false);
        if !allowed {
            return Err(Error::Forbidden("registration is disabled".into()));
        }
    }
    let name = b.display_name.clone().unwrap_or_else(|| b.email.split('@').next().unwrap_or("").to_string());
    let id = uuid::Uuid::new_v4();
    sqlx::query("INSERT INTO users (id, email, display_name, password_hash, created_at, updated_at) VALUES ($1,$2,$3,$4,$5,$5)")
        .bind(id.to_string())
        .bind(b.email.trim())
        .bind(&name)
        .bind(hash)
        .bind(db::now())
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    roles::assign(&st.pool, id, if first { "administrator" } else { "subscriber" }).await?;
    audit::log(&st.pool, Some(id), "user.registered", "user", Some(&id.to_string()), json!({"first": first})).await;
    st.events.emit("user.registered", json!({"id": id, "email": b.email}));
    let token = auth::create_session(&st.pool, id, st.config.session_ttl_hours, None).await?;
    let user = auth::load_user(&st.pool, id, b.email.trim().to_string(), name).await?;
    Ok((jar.add(auth::session_cookie(&st, token.clone())), Json(json!({"user": user_json(&user), "token": token}))))
}

#[derive(Deserialize)]
struct ChangePw {
    current_password: String,
    new_password: String,
}

async fn change_password(State(st): State<AppState>, user: CurrentUser, Json(b): Json<ChangePw>) -> Result<Json<Value>> {
    validate_credentials(&user.email, &b.new_password)?;
    let (h,): (String,) = sqlx::query_as("SELECT password_hash FROM users WHERE id=$1").bind(user.id.to_string()).fetch_one(&st.pool).await?;
    if !auth::verify_password(&b.current_password, &h).await {
        return Err(Error::Forbidden("current password is incorrect".into()));
    }
    let nh = auth::hash_password(&b.new_password).await?;
    sqlx::query("UPDATE users SET password_hash=$2, updated_at=$3 WHERE id=$1").bind(user.id.to_string()).bind(nh).bind(db::now()).execute(&st.pool).await?;
    audit::log(&st.pool, Some(user.id), "auth.password_changed", "user", Some(&user.id.to_string()), json!({})).await;
    Ok(Json(json!({"ok": true})))
}
