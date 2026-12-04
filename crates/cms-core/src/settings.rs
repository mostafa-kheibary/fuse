use crate::db::{self, Pool};
use crate::Result;
use serde_json::Value;

pub async fn get(pool: &Pool, key: &str) -> Result<Option<Value>> {
    let r: Option<(String,)> = sqlx::query_as("SELECT value FROM settings WHERE key = $1")
        .bind(key)
        .fetch_optional(pool)
        .await?;
    Ok(r.map(|r| db::parse_json(&r.0)))
}

pub async fn set(pool: &Pool, key: &str, value: &Value) -> Result<()> {
    sqlx::query(
        "INSERT INTO settings (key, value, updated_at) VALUES ($1,$2,$3)
         ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value, updated_at = EXCLUDED.updated_at",
    )
    .bind(key)
    .bind(db::json(value))
    .bind(db::now())
    .execute(pool)
    .await?;
    Ok(())
}

/// All settings as a JSON object. If `prefix` is given, only keys starting with it.
pub async fn all(pool: &Pool, prefix: Option<&str>) -> Result<Value> {
    let rows: Vec<(String, String)> = match prefix {
        Some(p) => {
            sqlx::query_as("SELECT key, value FROM settings WHERE key LIKE $1 ORDER BY key")
                .bind(format!("{p}%"))
                .fetch_all(pool)
                .await?
        }
        None => sqlx::query_as("SELECT key, value FROM settings ORDER BY key").fetch_all(pool).await?,
    };
    Ok(Value::Object(rows.into_iter().map(|(k, v)| (k, db::parse_json(&v))).collect()))
}
