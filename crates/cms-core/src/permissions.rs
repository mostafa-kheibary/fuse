use crate::Result;
use sqlx::PgPool;

/// Core permission names (registered by migration 0001; listed here for reference).
pub const CORE: &[(&str, &str)] = &[
    ("admin.access", "Access the administration panel"),
    ("users.read", "View users"),
    ("users.write", "Create, edit and delete users"),
    ("roles.manage", "Manage roles and permissions"),
    ("content.read", "View all content including drafts"),
    ("content.create", "Create content"),
    ("content.update", "Edit content"),
    ("content.delete", "Delete content"),
    ("content.publish", "Publish content"),
    ("content_types.manage", "Manage content types"),
    ("taxonomy.manage", "Manage categories and tags"),
    ("media.read", "View media library"),
    ("media.upload", "Upload media"),
    ("media.delete", "Delete media"),
    ("settings.read", "View settings"),
    ("settings.write", "Change settings"),
    ("plugins.manage", "Manage plugins"),
    ("themes.manage", "Manage themes and edit theme content"),
    ("audit.read", "View audit logs"),
    ("jobs.manage", "View and manage background jobs"),
];

/// Register (idempotently) a permission. The `administrator` role always holds every permission.
pub async fn register(pool: &PgPool, name: &str, description: &str) -> Result<()> {
    sqlx::query(
        "INSERT INTO permissions (name, description) VALUES ($1, $2)
         ON CONFLICT (name) DO UPDATE SET description = EXCLUDED.description",
    )
    .bind(name)
    .bind(description)
    .execute(pool)
    .await?;
    sqlx::query(
        "INSERT INTO role_permissions (role_id, permission_id)
         SELECT r.id, p.id FROM roles r, permissions p WHERE r.name = 'administrator' AND p.name = $1
         ON CONFLICT DO NOTHING",
    )
    .bind(name)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn list(pool: &PgPool) -> Result<Vec<serde_json::Value>> {
    let rows: Vec<(serde_json::Value,)> = sqlx::query_as(
        "SELECT jsonb_build_object('id', id, 'name', name, 'description', description) FROM permissions ORDER BY name",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(|r| r.0).collect())
}
