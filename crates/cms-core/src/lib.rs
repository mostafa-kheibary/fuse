//! Fuse core: config, state, db, auth, content, media, events, jobs, REST API.
pub mod api;
pub mod archive;
pub mod audit;
pub mod auth;
pub mod config;
pub mod content;
pub mod db;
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

pub use db::Pool;

/// Shared application state. Cheap to clone.
#[derive(Clone)]
pub struct AppState {
    pub pool: Pool,
    pub config: Arc<Config>,
    pub events: EventBus,
}

impl AppState {
    pub fn new(pool: Pool, config: Config) -> Self {
        Self { pool, config: Arc::new(config), events: EventBus::new() }
    }
}

/// Connect to the database named by `DATABASE_URL` (see [`db`]).
pub async fn connect(config: &Config) -> anyhow::Result<Pool> {
    db::connect(&config.database_url, config.db_max_connections).await
}

/// Apply core migrations (crates/cms-core/migrations), embedded at compile time.
pub async fn run_migrations(pool: &Pool) -> anyhow::Result<()> {
    sqlx::migrate!("./migrations").run(pool).await?;
    Ok(())
}

/// Create the first administrator from `ADMIN_EMAIL` / `ADMIN_PASSWORD` when no user has that email yet.
/// Does nothing when either variable is unset, and never changes an existing user.
pub async fn ensure_admin(pool: &Pool) -> anyhow::Result<()> {
    let email = std::env::var("ADMIN_EMAIL").unwrap_or_default().trim().to_string();
    let password = std::env::var("ADMIN_PASSWORD").unwrap_or_default();
    if email.is_empty() || password.is_empty() {
        return Ok(());
    }
    if !email.contains('@') || password.len() < 8 {
        anyhow::bail!("ADMIN_EMAIL must be an email address and ADMIN_PASSWORD at least 8 characters");
    }
    let existing: Option<(String,)> = sqlx::query_as("SELECT id FROM users WHERE lower(email) = lower($1)")
        .bind(&email)
        .fetch_optional(pool)
        .await?;
    if existing.is_some() {
        return Ok(());
    }
    let hash = auth::hash_password(&password).await?;
    let name = email.split('@').next().unwrap_or("admin").to_string();
    let id = uuid::Uuid::new_v4();
    let now = db::now();
    sqlx::query("INSERT INTO users (id, email, display_name, password_hash, created_at, updated_at) VALUES ($1,$2,$3,$4,$5,$5)")
        .bind(id.to_string())
        .bind(&email)
        .bind(&name)
        .bind(hash)
        .bind(now)
        .execute(pool)
        .await?;
    roles::assign(pool, id, "administrator").await?;
    tracing::info!("created administrator {email} from ADMIN_EMAIL");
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
