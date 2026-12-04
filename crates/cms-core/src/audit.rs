use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

/// Record an audit log entry. Failures are logged, never propagated.
pub async fn log(pool: &PgPool, user_id: Option<Uuid>, action: &str, entity: &str, entity_id: Option<&str>, details: Value) {
    let r = sqlx::query(
        "INSERT INTO audit_logs (user_id, action, entity, entity_id, details) VALUES ($1,$2,$3,$4,$5)",
    )
    .bind(user_id)
    .bind(action)
    .bind(entity)
    .bind(entity_id)
    .bind(details)
    .execute(pool)
    .await;
    if let Err(e) = r {
        tracing::warn!(error = %e, "failed to write audit log");
    }
}
