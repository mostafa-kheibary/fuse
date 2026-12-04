use std::collections::HashMap;

use crate::db::{self, Pool};
use crate::{Error, Result};
use serde_json::{json, Value};
use uuid::Uuid;

/// Grant permissions (by name) to a role (by name), creating the role if needed.
/// Unknown permission names are registered with an empty description.
pub async fn grant(pool: &Pool, role: &str, perms: &[&str]) -> Result<()> {
    let role_id = ensure(pool, role, "").await?.to_string();
    for p in perms {
        sqlx::query("INSERT INTO permissions (id, name, description) VALUES ($1, $2, '') ON CONFLICT (name) DO NOTHING")
            .bind(db::new_id())
            .bind(*p)
            .execute(pool)
            .await?;
        sqlx::query(
            "INSERT INTO role_permissions (role_id, permission_id)
             SELECT $1, id FROM permissions WHERE name = $2 ON CONFLICT DO NOTHING",
        )
        .bind(&role_id)
        .bind(*p)
        .execute(pool)
        .await?;
    }
    Ok(())
}

pub async fn revoke(pool: &Pool, role: &str, perms: &[&str]) -> Result<()> {
    for p in perms {
        sqlx::query(
            "DELETE FROM role_permissions WHERE role_id = (SELECT id FROM roles WHERE name=$1)
             AND permission_id = (SELECT id FROM permissions WHERE name=$2)",
        )
        .bind(role)
        .bind(*p)
        .execute(pool)
        .await?;
    }
    Ok(())
}

/// Create a role if missing; returns its id.
pub async fn ensure(pool: &Pool, name: &str, description: &str) -> Result<Uuid> {
    if name.trim().is_empty() {
        return Err(Error::BadRequest("role name required".into()));
    }
    let (id,): (String,) = sqlx::query_as(
        "INSERT INTO roles (id, name, description, created_at) VALUES ($1, $2, $3, $4)
         ON CONFLICT (name) DO UPDATE SET name = EXCLUDED.name RETURNING id",
    )
    .bind(db::new_id())
    .bind(name)
    .bind(description)
    .bind(db::now())
    .fetch_one(pool)
    .await?;
    db::uuid(&id)
}

pub async fn assign(pool: &Pool, user_id: Uuid, role: &str) -> Result<()> {
    let id = ensure(pool, role, "").await?;
    sqlx::query("INSERT INTO user_roles (user_id, role_id) VALUES ($1,$2) ON CONFLICT DO NOTHING")
        .bind(user_id.to_string())
        .bind(id.to_string())
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn list(pool: &Pool) -> Result<Vec<Value>> {
    let links: Vec<(String, String)> = sqlx::query_as(
        "SELECT rp.role_id, p.name FROM role_permissions rp JOIN permissions p ON p.id = rp.permission_id ORDER BY p.name",
    )
    .fetch_all(pool)
    .await?;
    let mut perms: HashMap<String, Vec<String>> = HashMap::new();
    for (role_id, name) in links {
        perms.entry(role_id).or_default().push(name);
    }
    let rows = sqlx::query("SELECT id, name, description, system FROM roles ORDER BY name").fetch_all(pool).await?;
    let mut out = db::rows_to_json(&rows, &[], &["system"]);
    for r in &mut out {
        let p = r["id"].as_str().and_then(|id| perms.remove(id)).unwrap_or_default();
        r["permissions"] = json!(p);
    }
    Ok(out)
}
