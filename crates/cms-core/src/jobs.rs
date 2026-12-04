//! Database-backed job queue and a simple polling worker.
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Utc};
use serde_json::Value;
use uuid::Uuid;

use crate::db::{self, Pool};
use crate::{AppState, Result};

pub type BoxFut = Pin<Box<dyn Future<Output = std::result::Result<(), String>> + Send>>;
pub type Handler = Arc<dyn Fn(AppState, Value) -> BoxFut + Send + Sync>;

/// Enqueue a one-off (optionally delayed) job. Returns its id.
pub async fn enqueue(pool: &Pool, kind: &str, payload: Value, run_at: Option<DateTime<Utc>>, plugin_id: Option<&str>, max_attempts: i32) -> Result<Uuid> {
    let id = Uuid::new_v4();
    let now = Utc::now();
    sqlx::query("INSERT INTO jobs (id, kind, payload, run_at, plugin_id, max_attempts, created_at) VALUES ($1,$2,$3,$4,$5,$6,$7)")
        .bind(id.to_string())
        .bind(kind)
        .bind(db::json(&payload))
        .bind(db::ts(run_at.unwrap_or(now)))
        .bind(plugin_id)
        .bind(max_attempts.max(1) as i64)
        .bind(db::ts(now))
        .execute(pool)
        .await?;
    Ok(id)
}

pub async fn cancel(pool: &Pool, id: Uuid) -> Result<bool> {
    let r = sqlx::query("UPDATE jobs SET status='cancelled', finished_at=$2 WHERE id=$1 AND status='pending'")
        .bind(id.to_string())
        .bind(db::now())
        .execute(pool)
        .await?;
    Ok(r.rows_affected() > 0)
}

pub async fn log(pool: &Pool, job_id: Uuid, level: &str, message: &str) {
    let _ = sqlx::query("INSERT INTO job_logs (id, job_id, level, message, created_at) VALUES ($1,$2,$3,$4,$5)")
        .bind(db::new_id())
        .bind(job_id.to_string())
        .bind(level)
        .bind(message)
        .bind(db::now())
        .execute(pool)
        .await;
}

/// Delay before retrying a job that has failed `attempts` times: 20s, 40s, ... capped near 3 hours.
fn retry_delay(attempts: i64) -> chrono::Duration {
    chrono::Duration::seconds(10 * (1i64 << attempts.clamp(0, 10)))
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
        let pool = &self.state.pool;
        // Pick a due job, then claim it; if another worker claimed it first, pick again.
        let (id, kind, payload, attempts, max) = loop {
            let due: Option<(String,)> =
                sqlx::query_as("SELECT id FROM jobs WHERE status='pending' AND run_at <= $1 ORDER BY run_at LIMIT 1")
                    .bind(db::now())
                    .fetch_optional(pool)
                    .await?;
            let Some((id,)) = due else { return Ok(false) };
            let claimed: Option<(String, String, i64, i64)> = sqlx::query_as(
                "UPDATE jobs SET status='running', started_at=$2, attempts=attempts+1
                 WHERE id=$1 AND status='pending' RETURNING kind, payload, attempts, max_attempts",
            )
            .bind(&id)
            .bind(db::now())
            .fetch_optional(pool)
            .await?;
            if let Some((kind, payload, attempts, max)) = claimed {
                break (id, kind, db::parse_json(&payload), attempts, max);
            }
        };
        let job_id = db::uuid(&id)?;
        let handler = self.handlers.read().unwrap().get(&kind).cloned();
        let result = match handler {
            Some(h) => h(self.state.clone(), payload).await,
            None => Err(format!("no handler registered for job kind '{kind}'")),
        };
        match result {
            Ok(()) => {
                sqlx::query("UPDATE jobs SET status='done', finished_at=$2, last_error=NULL WHERE id=$1")
                    .bind(&id)
                    .bind(db::now())
                    .execute(pool)
                    .await?;
                log(pool, job_id, "info", "completed").await;
            }
            Err(e) => {
                log(pool, job_id, "error", &e).await;
                if attempts >= max {
                    sqlx::query("UPDATE jobs SET status='failed', finished_at=$3, last_error=$2 WHERE id=$1")
                        .bind(&id)
                        .bind(&e)
                        .bind(db::now())
                        .execute(pool)
                        .await?;
                } else {
                    sqlx::query("UPDATE jobs SET status='pending', last_error=$2, run_at=$3 WHERE id=$1")
                        .bind(&id)
                        .bind(&e)
                        .bind(db::ts(Utc::now() + retry_delay(attempts)))
                        .execute(pool)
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
                    let _ = sqlx::query("DELETE FROM sessions WHERE expires_at < $1").bind(db::now()).execute(&self.state.pool).await;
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retry_backoff() {
        assert_eq!(retry_delay(1).num_seconds(), 20);
        assert_eq!(retry_delay(3).num_seconds(), 80);
        assert_eq!(retry_delay(99).num_seconds(), 10 * 1024);
    }
}
