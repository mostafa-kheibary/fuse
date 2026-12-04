use serde_json::Value;
use uuid::Uuid;

use crate::db::{self, Pool};

/// Record an audit log entry. Failures are logged, never propagated.
pub async fn log(pool: &Pool, user_id: Option<Uuid>, action: &str, entity: &str, entity_id: Option<&str>, details: Value) {
    let r = sqlx::query(
        "INSERT INTO audit_logs (id, user_id, action, entity, entity_id, details, created_at) VALUES ($1,$2,$3,$4,$5,$6,$7)",
    )
    .bind(db::new_id())
    .bind(user_id.map(|u| u.to_string()))
    .bind(action)
    .bind(entity)
    .bind(entity_id)
    .bind(db::json(&details))
    .bind(db::now())
    .execute(pool)
    .await;
    if let Err(e) = r {
        tracing::warn!(error = %e, "failed to write audit log");
    }
}
