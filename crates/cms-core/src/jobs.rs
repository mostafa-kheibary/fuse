//! PostgreSQL-backed job queue and a simple polling worker.
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{AppState, Result};

pub type BoxFut = Pin<Box<dyn Future<Output = std::result::Result<(), String>> + Send>>;
pub type Handler = Arc<dyn Fn(AppState, Value) -> BoxFut + Send + Sync>;

/// Enqueue a one-off (optionally delayed) job. Returns its id.
pub async fn enqueue(pool: &PgPool, kind: &str, payload: Value, run_at: Option<DateTime<Utc>>, plugin_id: Option<&str>, max_attempts: i32) -> Result<Uuid> {
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO jobs (kind, payload, run_at, plugin_id, max_attempts) VALUES ($1,$2,COALESCE($3, now()),$4,$5) RETURNING id",
    )
    .bind(kind)
    .bind(payload)
    .bind(run_at)
    .bind(plugin_id)
    .bind(max_attempts.max(1))
    .fetch_one(pool)
    .await?;
    Ok(id)
}

pub async fn cancel(pool: &PgPool, id: Uuid) -> Result<bool> {
    let r = sqlx::query("UPDATE jobs SET status='cancelled', finished_at=now() WHERE id=$1 AND status='pending'")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(r.rows_affected() > 0)
}

pub async fn log(pool: &PgPool, job_id: Uuid, level: &str, message: &str) {
    let _ = sqlx::query("INSERT INTO job_logs (job_id, level, message) VALUES ($1,$2,$3)")
        .bind(job_id)
        .bind(level)
        .bind(message)
        .execute(pool)
        .await;
}

/// Job runner: register handlers by `kind`, then `spawn()`.
#[derive(Clone)]
pub struct JobRunner {
    state: AppState,
    handlers: Arc<std::sync::RwLock<HashMap<String, Handler>>>,
}

impl JobRunner {
    pub fn new(state: AppState) -> Self {
        Self { state, handlers: Default::default() }
    }

    pub fn register<F, Fut>(&self, kind: &str, f: F)
    where
        F: Fn(AppState, Value) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = std::result::Result<(), String>> + Send + 'static,
    {
        let h: Handler = Arc::new(move |s, v| Box::pin(f(s, v)));
        self.handlers.write().unwrap().insert(kind.to_string(), h);
    }

    /// Claim and run at most one due job. Returns true if one was processed.
    pub async fn tick(&self) -> Result<bool> {
        let row: Option<(Uuid, String, Value, i32, i32)> = sqlx::query_as(
            "UPDATE jobs SET status='running', started_at=now(), attempts=attempts+1
             WHERE id = (SELECT id FROM jobs WHERE status='pending' AND run_at <= now()
                         ORDER BY run_at FOR UPDATE SKIP LOCKED LIMIT 1)
             RETURNING id, kind, payload, attempts, max_attempts",
        )
        .fetch_optional(&self.state.pool)
        .await?;
        let Some((id, kind, payload, attempts, max)) = row else { return Ok(false) };
        let handler = self.handlers.read().unwrap().get(&kind).cloned();
        let result = match handler {
            Some(h) => h(self.state.clone(), payload).await,
            None => Err(format!("no handler registered for job kind '{kind}'")),
        };
        match result {
            Ok(()) => {
                sqlx::query("UPDATE jobs SET status='done', finished_at=now(), last_error=NULL WHERE id=$1")
                    .bind(id)
                    .execute(&self.state.pool)
                    .await?;
                log(&self.state.pool, id, "info", "completed").await;
            }
            Err(e) => {
                log(&self.state.pool, id, "error", &e).await;
                if attempts >= max {
                    sqlx::query("UPDATE jobs SET status='failed', finished_at=now(), last_error=$2 WHERE id=$1")
                        .bind(id)
                        .bind(&e)
                        .execute(&self.state.pool)
                        .await?;
                } else {
                    let backoff = 10i64 * (1i64 << attempts.min(10));
                    sqlx::query("UPDATE jobs SET status='pending', last_error=$2, run_at=now()+make_interval(secs => $3::double precision) WHERE id=$1")
                        .bind(id)
                        .bind(&e)
                        .bind(backoff as f64)
                        .execute(&self.state.pool)
                        .await?;
                }
            }
        }
        Ok(true)
    }

    /// Start the background loop: scheduled publishing, expired session cleanup, job processing.
    pub fn spawn(self) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            let mut last_cleanup = std::time::Instant::now();
            loop {
                if let Err(e) = crate::content::publish_scheduled(&self.state).await {
                    tracing::warn!(error = %e, "scheduled publish failed");
                }
                if last_cleanup.elapsed() > Duration::from_secs(3600) {
                    let _ = sqlx::query("DELETE FROM sessions WHERE expires_at < now()").execute(&self.state.pool).await;
                    last_cleanup = std::time::Instant::now();
                }
                loop {
                    match self.tick().await {
                        Ok(true) => continue,
                        Ok(false) => break,
                        Err(e) => {
                            tracing::warn!(error = %e, "job tick failed");
                            break;
                        }
                    }
                }
                tokio::time::sleep(Duration::from_secs(5)).await;
            }
        })
    }
}
