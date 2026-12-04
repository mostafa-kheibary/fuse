//! Fuse core: config, state, db, auth, content, media, events, jobs, REST API.
pub mod api;
pub mod audit;
pub mod auth;
pub mod config;
pub mod content;
pub mod error;
pub mod events;
pub mod jobs;
pub mod media;
pub mod permissions;
pub mod roles;
pub mod settings;
pub mod storage;
pub mod telemetry;
pub mod util;

use std::sync::Arc;

pub use config::Config;
pub use error::{ApiResult, Error, Result};
pub use events::{Event, EventBus};

use axum::Router;
use sqlx::PgPool;

/// Shared application state. Cheap to clone.
#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub config: Arc<Config>,
    pub events: EventBus,
}

impl AppState {
    pub fn new(pool: PgPool, config: Config) -> Self {
        Self { pool, config: Arc::new(config), events: EventBus::new() }
    }
}

/// Connect to Postgres using the config.
pub async fn connect(config: &Config) -> anyhow::Result<PgPool> {
    Ok(sqlx::postgres::PgPoolOptions::new()
        .max_connections(config.db_max_connections)
        .connect(&config.database_url)
        .await?)
}

/// Apply core migrations (crates/cms-core/migrations), embedded at compile time.
pub async fn run_migrations(pool: &PgPool) -> anyhow::Result<()> {
    sqlx::migrate!("./migrations").run(pool).await?;
    Ok(())
}

/// Core router: `/api/v1/*`, `/media/*` (uploaded files), `/healthz`. Returns a stateless router.
pub fn router(state: AppState) -> Router {
    let media_dir = state.config.media_dir();
    Router::new()
        .route("/healthz", axum::routing::get(api::healthz))
        .nest("/api/v1", api::routes())
        .nest_service("/media", tower_http::services::ServeDir::new(media_dir))
        .with_state(state)
}
