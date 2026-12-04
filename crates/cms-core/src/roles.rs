use crate::{Error, Result};
use sqlx::PgPool;
use uuid::Uuid;

/// Grant permissions (by name) to a role (by name), creating the role if needed.
/// Unknown permission names are registered with an empty description.
pub async fn grant(pool: &PgPool, role: &str, perms: &[&str]) -> Result<()> {
    let role_id = ensure(pool, role, "").await?;
    for p in perms {
        sqlx::query("INSERT INTO permissions (name, description) VALUES ($1, '') ON CONFLICT DO NOTHING")
            .bind(p)
            .execute(pool)
            .await?;
        sqlx::query(
            "INSERT INTO role_permissions (role_id, permission_id)
             SELECT $1, id FROM permissions WHERE name = $2 ON CONFLICT DO NOTHING",
        )
        .bind(role_id)
        .bind(p)
        .execute(pool)
        .await?;
    }
    Ok(())
}

pub async fn revoke(pool: &PgPool, role: &str, perms: &[&str]) -> Result<()> {
    for p in perms {
        sqlx::query(
            "DELETE FROM role_permissions WHERE role_id = (SELECT id FROM roles WHERE name=$1)
             AND permission_id = (SELECT id FROM permissions WHERE name=$2)",
        )
        .bind(role)
        .bind(p)
        .execute(pool)
        .await?;
    }
    Ok(())
}

/// Create a role if missing; returns its id.
pub async fn ensure(pool: &PgPool, name: &str, description: &str) -> Result<Uuid> {
    if name.trim().is_empty() {
        return Err(Error::BadRequest("role name required".into()));
    }
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO roles (name, description) VALUES ($1, $2)
         ON CONFLICT (name) DO UPDATE SET name = EXCLUDED.name RETURNING id",
    )
    .bind(name)
    .bind(description)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

pub async fn assign(pool: &PgPool, user_id: Uuid, role: &str) -> Result<()> {
    let id = ensure(pool, role, "").await?;
    sqlx::query("INSERT INTO user_roles (user_id, role_id) VALUES ($1,$2) ON CONFLICT DO NOTHING")
        .bind(user_id)
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn list(pool: &PgPool) -> Result<Vec<serde_json::Value>> {
    let rows: Vec<(serde_json::Value,)> = sqlx::query_as(
        "SELECT jsonb_build_object('id', r.id, 'name', r.name, 'description', r.description, 'system', r.system,
            'permissions', COALESCE((SELECT jsonb_agg(p.name ORDER BY p.name) FROM role_permissions rp
                JOIN permissions p ON p.id = rp.permission_id WHERE rp.role_id = r.id), '[]'::jsonb))
         FROM roles r ORDER BY r.name",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(|r| r.0).collect())
}
