//! Argon2id passwords, cookie/bearer sessions, `CurrentUser` extractor.
use std::collections::HashSet;

use argon2::password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use axum::extract::FromRequestParts;
use axum::http::{header, request::Parts};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use rand::RngCore;
use serde::Serialize;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::db::{self, Pool};
use crate::{AppState, Error, Result};

pub const SESSION_COOKIE: &str = "fuse_session";

#[derive(Debug, Clone, Serialize)]
pub struct CurrentUser {
    pub id: Uuid,
    pub email: String,
    pub display_name: String,
    pub roles: Vec<String>,
    pub permissions: HashSet<String>,
}

impl CurrentUser {
    pub fn can(&self, perm: &str) -> bool {
        self.permissions.contains(perm) || self.permissions.contains("*")
    }
    /// Returns Forbidden unless the user holds `perm`.
    pub fn require(&self, perm: &str) -> Result<()> {
        if self.can(perm) { Ok(()) } else { Err(Error::Forbidden(format!("missing permission {perm}"))) }
    }
}

/// Extractor variant that yields `None` for anonymous requests.
#[derive(Debug, Clone)]
pub struct OptionalUser(pub Option<CurrentUser>);

pub async fn hash_password(password: &str) -> Result<String> {
    let pw = password.to_string();
    tokio::task::spawn_blocking(move || {
        let salt = SaltString::generate(&mut OsRng);
        Argon2::default()
            .hash_password(pw.as_bytes(), &salt)
            .map(|h| h.to_string())
            .map_err(|e| Error::Internal(e.to_string()))
    })
    .await
    .map_err(|e| Error::Internal(e.to_string()))?
}

pub async fn verify_password(password: &str, hash: &str) -> bool {
    let (pw, hash) = (password.to_string(), hash.to_string());
    tokio::task::spawn_blocking(move || match PasswordHash::new(&hash) {
        Ok(p) => Argon2::default().verify_password(pw.as_bytes(), &p).is_ok(),
        Err(_) => false,
    })
    .await
    .unwrap_or(false)
}

fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

/// Create a session; returns the opaque token (only the SHA-256 is stored).
pub async fn create_session(pool: &Pool, user_id: Uuid, ttl_hours: i64, ua: Option<&str>) -> Result<String> {
    let mut b = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut b);
    let token = hex::encode(b);
    let now = chrono::Utc::now();
    sqlx::query("INSERT INTO sessions (id, token_hash, user_id, user_agent, created_at, expires_at) VALUES ($1,$2,$3,$4,$5,$6)")
        .bind(db::new_id())
        .bind(hash_token(&token))
        .bind(user_id.to_string())
        .bind(ua)
        .bind(db::ts(now))
        .bind(db::ts(now + chrono::Duration::hours(ttl_hours)))
        .execute(pool)
        .await?;
    Ok(token)
}

pub async fn destroy_session(pool: &Pool, token: &str) -> Result<()> {
    sqlx::query("DELETE FROM sessions WHERE token_hash = $1")
        .bind(hash_token(token))
        .execute(pool)
        .await?;
    Ok(())
}

pub fn session_cookie(state: &AppState, token: String) -> Cookie<'static> {
    let mut c = Cookie::new(SESSION_COOKIE, token);
    c.set_http_only(true);
    c.set_same_site(SameSite::Lax);
    c.set_path("/");
    c.set_secure(state.config.secure_cookies);
    c.set_max_age(time_dur(state.config.session_ttl_hours));
    c
}

fn time_dur(hours: i64) -> time::Duration {
    time::Duration::hours(hours)
}

pub fn clear_cookie() -> Cookie<'static> {
    let mut c = Cookie::new(SESSION_COOKIE, "");
    c.set_path("/");
    c.set_max_age(time::Duration::ZERO);
    c
}

/// Load the user (with roles and permissions) behind a session token, if valid.
pub async fn user_from_token(pool: &Pool, token: &str) -> Result<Option<CurrentUser>> {
    let row: Option<(String, String, String)> = sqlx::query_as(
        "SELECT u.id, u.email, u.display_name FROM sessions s JOIN users u ON u.id = s.user_id
         WHERE s.token_hash = $1 AND s.expires_at > $2 AND u.active = 1",
    )
    .bind(hash_token(token))
    .bind(db::now())
    .fetch_optional(pool)
    .await?;
    match row {
        Some((id, email, display_name)) => Ok(Some(load_user(pool, db::uuid(&id)?, email, display_name).await?)),
        None => Ok(None),
    }
}

pub async fn load_user(pool: &Pool, id: Uuid, email: String, display_name: String) -> Result<CurrentUser> {
    let roles: Vec<(String,)> = sqlx::query_as(
        "SELECT r.name FROM user_roles ur JOIN roles r ON r.id = ur.role_id WHERE ur.user_id = $1 ORDER BY r.name",
    )
    .bind(id.to_string())
    .fetch_all(pool)
    .await?;
    let perms: Vec<(String,)> = sqlx::query_as(
        "SELECT DISTINCT p.name FROM user_roles ur
         JOIN role_permissions rp ON rp.role_id = ur.role_id
         JOIN permissions p ON p.id = rp.permission_id WHERE ur.user_id = $1",
    )
    .bind(id.to_string())
    .fetch_all(pool)
    .await?;
    Ok(CurrentUser {
        id,
        email,
        display_name,
        roles: roles.into_iter().map(|r| r.0).collect(),
        permissions: perms.into_iter().map(|r| r.0).collect(),
    })
}

fn token_from_parts(parts: &Parts) -> Option<String> {
    let jar = CookieJar::from_headers(&parts.headers);
    if let Some(c) = jar.get(SESSION_COOKIE) {
        return Some(c.value().to_string());
    }
    parts
        .headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(|s| s.to_string())
}

#[axum::async_trait]
impl FromRequestParts<AppState> for CurrentUser {
    type Rejection = Error;
    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> std::result::Result<Self, Error> {
        let token = token_from_parts(parts).ok_or(Error::Unauthorized)?;
        user_from_token(&state.pool, &token).await?.ok_or(Error::Unauthorized)
    }
}

#[axum::async_trait]
impl FromRequestParts<AppState> for OptionalUser {
    type Rejection = Error;
    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> std::result::Result<Self, Error> {
        match token_from_parts(parts) {
            Some(t) => Ok(OptionalUser(user_from_token(&state.pool, &t).await?)),
            None => Ok(OptionalUser(None)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn password_roundtrip() {
        let h = hash_password("s3cret-pass").await.unwrap();
        assert!(h.starts_with("$argon2id$"));
        assert!(verify_password("s3cret-pass", &h).await);
        assert!(!verify_password("wrong", &h).await);
    }
    #[test]
    fn can_checks() {
        let u = CurrentUser { id: Uuid::nil(), email: "a".into(), display_name: "a".into(), roles: vec![], permissions: ["x.y".to_string()].into() };
        assert!(u.can("x.y") && !u.can("x.z"));
        assert!(u.require("x.z").is_err());
    }
}
