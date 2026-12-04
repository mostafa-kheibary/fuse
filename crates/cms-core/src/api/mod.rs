//! REST API under `/api/v1`.
use axum::{extract::State, routing::get, Json, Router};
use serde_json::{json, Value};

use crate::AppState;

mod auth_routes;
mod admin_routes;
mod content_routes;
mod media_routes;

pub async fn healthz(State(st): State<AppState>) -> Json<Value> {
    let db = sqlx::query("SELECT 1").execute(&st.pool).await.is_ok();
    Json(json!({"status": if db {"ok"} else {"degraded"}, "db": db, "version": env!("CARGO_PKG_VERSION")}))
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/health", get(healthz))
        .merge(auth_routes::routes())
        .merge(admin_routes::routes())
        .merge(content_routes::routes())
        .merge(media_routes::routes())
}
