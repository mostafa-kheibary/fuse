use crate::Result;
use serde_json::Value;
use sqlx::PgPool;

pub async fn get(pool: &PgPool, key: &str) -> Result<Option<Value>> {
    let r: Option<(Value,)> = sqlx::query_as("SELECT value FROM settings WHERE key = $1")
        .bind(key)
        .fetch_optional(pool)
        .await?;
    Ok(r.map(|r| r.0))
}

pub async fn set(pool: &PgPool, key: &str, value: &Value) -> Result<()> {
    sqlx::query(
        "INSERT INTO settings (key, value) VALUES ($1,$2)
         ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value, updated_at = now()",
    )
    .bind(key)
    .bind(value)
    .execute(pool)
    .await?;
    Ok(())
}

/// All settings as a JSON object. If `prefix` is given, only keys starting with it.
pub async fn all(pool: &PgPool, prefix: Option<&str>) -> Result<Value> {
    let rows: Vec<(String, Value)> = sqlx::query_as(
        "SELECT key, value FROM settings WHERE ($1::text IS NULL OR key LIKE $1 || '%') ORDER BY key",
    )
    .bind(prefix)
    .fetch_all(pool)
    .await?;
    Ok(Value::Object(rows.into_iter().collect()))
}
