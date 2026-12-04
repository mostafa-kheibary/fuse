//! Database access through sqlx's `Any` driver.
//!
//! The same SQL runs on every supported database. `DATABASE_URL` alone picks the database:
//! `sqlite://data/fuse.db` (the default) or `postgres://user:pass@host/db`.
//!
//! To keep the SQL portable, the schema only uses types every database stores the same way:
//!
//! | Rust value        | Column   | Helper                                   |
//! |-------------------|----------|------------------------------------------|
//! | `Uuid`            | `TEXT`   | [`new_id`], `id.to_string()`, [`uuid`]    |
//! | `DateTime<Utc>`   | `TEXT`   | [`now`], [`ts`], [`parse_ts`]            |
//! | JSON (`Value`)    | `TEXT`   | [`json`], [`parse_json`]                 |
//! | `bool`, integers  | `BIGINT` | [`flag`], `i64`                          |
//!
//! Rules for queries: placeholders are `$1`, `$2`, ...; ids and timestamps are generated in Rust and
//! bound (there are no column defaults for them and no `now()` in SQL); JSON is built in Rust from rows
//! (see [`row_to_json`]) rather than with database functions.
use std::sync::OnceLock;

use chrono::{DateTime, SecondsFormat, Utc};
use serde_json::{Map, Value};
use sqlx::any::{AnyPoolOptions, AnyTypeInfoKind};
use sqlx::{Column, Row as _, ValueRef as _};
use uuid::Uuid;

use crate::{Error, Result};

pub type Pool = sqlx::AnyPool;
pub type Row = sqlx::any::AnyRow;
pub type Tx<'c> = sqlx::Transaction<'c, sqlx::Any>;

/// The database behind the pool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Sqlite,
    Postgres,
}

static KIND: OnceLock<Kind> = OnceLock::new();

/// The database this process is connected to (SQLite until [`connect`] has run).
pub fn kind() -> Kind {
    KIND.get().copied().unwrap_or(Kind::Sqlite)
}

/// Which database a URL points at, from its scheme.
pub fn kind_of_url(url: &str) -> anyhow::Result<Kind> {
    match url.split(':').next().unwrap_or("") {
        "sqlite" => Ok(Kind::Sqlite),
        "postgres" | "postgresql" => Ok(Kind::Postgres),
        other => anyhow::bail!("unsupported DATABASE_URL scheme `{other}` (use sqlite:// or postgres://)"),
    }
}

/// Open the connection pool. For SQLite the database file and its directory are created if missing.
pub async fn connect(url: &str, max_connections: u32) -> anyhow::Result<Pool> {
    sqlx::any::install_default_drivers();
    let kind = kind_of_url(url)?;
    let mut url = url.to_string();
    if kind == Kind::Sqlite {
        let path = url.trim_start_matches("sqlite://").trim_start_matches("sqlite:");
        let path = path.split('?').next().unwrap_or("");
        if !path.is_empty() && path != ":memory:" {
            if let Some(dir) = std::path::Path::new(path).parent().filter(|d| !d.as_os_str().is_empty()) {
                std::fs::create_dir_all(dir)?;
            }
        }
        if !url.contains("mode=") && !url.contains(":memory:") {
            url.push_str(if url.contains('?') { "&mode=rwc" } else { "?mode=rwc" });
        }
    }
    let pool = AnyPoolOptions::new()
        .max_connections(max_connections)
        .after_connect(move |conn, _| {
            Box::pin(async move {
                if kind == Kind::Sqlite {
                    // WAL lets readers work during a write; busy_timeout queues writers instead of failing.
                    for pragma in ["PRAGMA journal_mode = WAL", "PRAGMA busy_timeout = 5000", "PRAGMA foreign_keys = ON"] {
                        sqlx::query(pragma).execute(&mut *conn).await?;
                    }
                }
                Ok(())
            })
        })
        .connect(&url)
        .await?;
    let _ = KIND.set(kind);
    Ok(pool)
}

/// Start a write transaction. On SQLite it takes the write lock up front (`BEGIN IMMEDIATE`), so a
/// transaction that reads before it writes waits for other writers instead of failing.
pub async fn begin(pool: &Pool) -> Result<Tx<'static>> {
    Ok(match kind() {
        Kind::Sqlite => pool.begin_with("BEGIN IMMEDIATE").await?,
        Kind::Postgres => pool.begin().await?,
    })
}

/// `$start, $start+1, ...` (`count` placeholders) for an `IN (...)` list.
pub fn placeholders(start: usize, count: usize) -> String {
    (start..start + count).map(|i| format!("${i}")).collect::<Vec<_>>().join(",")
}

/// Pattern for `lower(column) LIKE $n`: matches rows containing `term`, ignoring case.
pub fn like_contains(term: &str) -> String {
    format!("%{}%", term.trim().to_lowercase())
}

// ---------------------------------------------------------------- values

/// A new random id (UUID v4) as stored in the database.
pub fn new_id() -> String {
    Uuid::new_v4().to_string()
}

/// Parse an id read from the database.
pub fn uuid(s: &str) -> Result<Uuid> {
    Uuid::parse_str(s).map_err(|_| Error::Internal(format!("invalid id in database: {s}")))
}

/// Timestamp as stored: UTC, RFC 3339, millisecond precision. Fixed width, so text order is time order.
pub fn ts(t: DateTime<Utc>) -> String {
    t.to_rfc3339_opts(SecondsFormat::Millis, true)
}

/// The current time, as stored.
pub fn now() -> String {
    ts(Utc::now())
}

/// Parse a stored timestamp.
pub fn parse_ts(s: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(s).ok().map(|t| t.with_timezone(&Utc))
}

/// JSON as stored.
pub fn json(v: &Value) -> String {
    v.to_string()
}

/// Parse stored JSON (`null` if the text is not JSON).
pub fn parse_json(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

/// A boolean as stored.
pub fn flag(b: bool) -> i64 {
    b as i64
}

// ---------------------------------------------------------------- rows

/// One column of a row as JSON: integers and floats become numbers, text a string, `NULL` null.
pub fn column_to_json(row: &Row, index: usize) -> Value {
    let Ok(raw) = row.try_get_raw(index) else { return Value::Null };
    if raw.is_null() {
        return Value::Null;
    }
    match raw.type_info().kind() {
        AnyTypeInfoKind::Null => Value::Null,
        AnyTypeInfoKind::Bool => row.try_get::<bool, _>(index).map(Value::from).unwrap_or(Value::Null),
        AnyTypeInfoKind::SmallInt | AnyTypeInfoKind::Integer | AnyTypeInfoKind::BigInt => {
            row.try_get::<i64, _>(index).map(Value::from).unwrap_or(Value::Null)
        }
        AnyTypeInfoKind::Real | AnyTypeInfoKind::Double => {
            row.try_get::<f64, _>(index).map(Value::from).unwrap_or(Value::Null)
        }
        AnyTypeInfoKind::Text => row.try_get::<String, _>(index).map(Value::from).unwrap_or(Value::Null),
        AnyTypeInfoKind::Blob => Value::Null,
    }
}

/// A row as a JSON object keyed by column name.
///
/// Columns named in `json_columns` hold JSON text and are parsed; columns named in `bool_columns` hold
/// 0/1 and become `true`/`false`.
pub fn row_to_json(row: &Row, json_columns: &[&str], bool_columns: &[&str]) -> Value {
    let mut out = Map::new();
    for (i, col) in row.columns().iter().enumerate() {
        let name = col.name();
        let mut v = column_to_json(row, i);
        if json_columns.contains(&name) {
            if let Value::String(s) = &v {
                v = parse_json(s);
            }
        } else if bool_columns.contains(&name) {
            if let Some(n) = v.as_i64() {
                v = Value::Bool(n != 0);
            }
        }
        out.insert(name.to_string(), v);
    }
    Value::Object(out)
}

/// [`row_to_json`] for a list of rows.
pub fn rows_to_json(rows: &[Row], json_columns: &[&str], bool_columns: &[&str]) -> Vec<Value> {
    rows.iter().map(|r| row_to_json(r, json_columns, bool_columns)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_scheme_picks_the_database() {
        assert_eq!(kind_of_url("sqlite://data/fuse.db").unwrap(), Kind::Sqlite);
        assert_eq!(kind_of_url("postgres://u:p@localhost/db").unwrap(), Kind::Postgres);
        assert!(kind_of_url("mysql://localhost/db").is_err());
    }

    #[test]
    fn timestamps_round_trip_and_sort_as_text() {
        let a = parse_ts("2026-01-02T03:04:05.006Z").unwrap();
        assert_eq!(ts(a), "2026-01-02T03:04:05.006Z");
        assert!(ts(a) < ts(a + chrono::Duration::milliseconds(1)));
    }

    #[test]
    fn query_helpers() {
        assert_eq!(placeholders(2, 3), "$2,$3,$4");
        assert_eq!(placeholders(1, 0), "");
        assert_eq!(like_contains(" Hello "), "%hello%");
    }
}
