//! Theme field storage: key-value rows in core `theme_settings`
//! (`value` = published, `draft` = unpublished edit) + `theme_revisions` history.
use cms_core::db::{self, Pool};
use serde::Serialize;
use serde_json::{Map, Value};
use uuid::Uuid;

pub type Values = Map<String, Value>;

pub async fn ensure_schema(pool: &Pool) -> anyhow::Result<()> {
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS theme_revisions (
            id         TEXT PRIMARY KEY,
            theme      TEXT NOT NULL,
            snapshot   TEXT NOT NULL,
            message    TEXT NOT NULL DEFAULT '',
            created_by TEXT,
            created_at TEXT NOT NULL
        )",
    )
    .execute(pool)
    .await?;
    sqlx::query("CREATE INDEX IF NOT EXISTS theme_revisions_theme_idx ON theme_revisions (theme, created_at DESC)")
        .execute(pool)
        .await?;
    Ok(())
}

fn values(rows: Vec<(String, String)>) -> Values {
    rows.into_iter().map(|(k, v)| (k, db::parse_json(&v))).collect()
}

pub async fn published(pool: &Pool, theme: &str) -> anyhow::Result<Values> {
    let rows: Vec<(String, String)> = sqlx::query_as("SELECT key, value FROM theme_settings WHERE theme = $1 AND value IS NOT NULL")
        .bind(theme)
        .fetch_all(pool)
        .await?;
    Ok(values(rows))
}

/// Only the unpublished edits. SQL NULL means "no draft"; the JSON text `null` is a draft that resets the field.
pub async fn draft(pool: &Pool, theme: &str) -> anyhow::Result<Values> {
    let rows: Vec<(String, String)> = sqlx::query_as("SELECT key, draft FROM theme_settings WHERE theme = $1 AND draft IS NOT NULL")
        .bind(theme)
        .fetch_all(pool)
        .await?;
    Ok(values(rows))
}

/// Published values overlaid with draft edits (a `null` draft resets the field to its default).
pub fn overlay(mut base: Values, draft: &Values) -> Values {
    for (k, v) in draft {
        if v.is_null() {
            base.remove(k);
        } else {
            base.insert(k.clone(), v.clone());
        }
    }
    base
}

pub async fn effective(pool: &Pool, theme: &str, use_draft: bool) -> anyhow::Result<Values> {
    let p = published(pool, theme).await?;
    if use_draft {
        Ok(overlay(p, &draft(pool, theme).await?))
    } else {
        Ok(p)
    }
}

pub async fn set_draft(pool: &Pool, theme: &str, values: &Values) -> anyhow::Result<()> {
    let mut tx = db::begin(pool).await?;
    let now = db::now();
    for (k, v) in values {
        sqlx::query(
            "INSERT INTO theme_settings (theme, key, draft, updated_at) VALUES ($1,$2,$3,$4)
             ON CONFLICT (theme, key) DO UPDATE SET draft = EXCLUDED.draft, updated_at = EXCLUDED.updated_at",
        )
        .bind(theme)
        .bind(k)
        .bind(db::json(v))
        .bind(&now)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn discard_draft(pool: &Pool, theme: &str) -> anyhow::Result<()> {
    let mut tx = db::begin(pool).await?;
    sqlx::query("UPDATE theme_settings SET draft = NULL, updated_at = $2 WHERE theme = $1 AND draft IS NOT NULL")
        .bind(theme)
        .bind(db::now())
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM theme_settings WHERE theme = $1 AND value IS NULL AND draft IS NULL").bind(theme).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}

/// Snapshot the resulting published state as a revision, then promote drafts.
pub async fn publish(pool: &Pool, theme: &str, message: &str, user: Option<Uuid>) -> anyhow::Result<Uuid> {
    let mut tx = db::begin(pool).await?;
    let now = db::now();
    sqlx::query("UPDATE theme_settings SET value = draft, draft = NULL, updated_at = $2 WHERE theme = $1 AND draft IS NOT NULL")
        .bind(theme)
        .bind(&now)
        .execute(&mut *tx)
        .await?;
    // A published JSON `null` means "back to the default": drop the row.
    sqlx::query("DELETE FROM theme_settings WHERE theme = $1 AND (value IS NULL OR value = 'null')")
        .bind(theme)
        .execute(&mut *tx)
        .await?;
    let rows: Vec<(String, String)> = sqlx::query_as("SELECT key, value FROM theme_settings WHERE theme = $1")
        .bind(theme)
        .fetch_all(&mut *tx)
        .await?;
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO theme_revisions (id, theme, snapshot, message, created_by, created_at) VALUES ($1,$2,$3,$4,$5,$6)")
        .bind(id.to_string())
        .bind(theme)
        .bind(db::json(&Value::Object(values(rows))))
        .bind(message)
        .bind(user.map(|u| u.to_string()))
        .bind(&now)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(id)
}

#[derive(Serialize)]
pub struct Revision {
    pub id: Uuid,
    pub message: String,
    pub created_by: Option<Uuid>,
    /// As stored: UTC, RFC 3339, milliseconds.
    pub created_at: String,
    pub field_count: usize,
}

pub async fn revisions(pool: &Pool, theme: &str, limit: i64) -> anyhow::Result<Vec<Revision>> {
    let rows: Vec<(String, String, Option<String>, String, String)> =
        sqlx::query_as("SELECT id, message, created_by, created_at, snapshot FROM theme_revisions WHERE theme = $1 ORDER BY created_at DESC, id LIMIT $2")
            .bind(theme)
            .bind(limit)
            .fetch_all(pool)
            .await?;
    rows.into_iter()
        .map(|(id, message, created_by, created_at, snapshot)| {
            Ok(Revision {
                id: db::uuid(&id)?,
                message,
                created_by: created_by.as_deref().map(db::uuid).transpose()?,
                created_at,
                field_count: db::parse_json(&snapshot).as_object().map(|o| o.len()).unwrap_or(0),
            })
        })
        .collect()
}

/// Load a revision into the draft (publish afterwards to make it live).
pub async fn restore_to_draft(pool: &Pool, theme: &str, revision: Uuid) -> anyhow::Result<Option<usize>> {
    let row: Option<(String,)> = sqlx::query_as("SELECT snapshot FROM theme_revisions WHERE id = $1 AND theme = $2")
        .bind(revision.to_string())
        .bind(theme)
        .fetch_optional(pool)
        .await?;
    let Some((snapshot,)) = row else { return Ok(None) };
    let snap = match db::parse_json(&snapshot) {
        Value::Object(o) => o,
        _ => Map::new(),
    };
    let current = published(pool, theme).await?;
    let mut d = snap.clone();
    for k in current.keys() {
        if !snap.contains_key(k) {
            d.insert(k.clone(), Value::Null); // reset to default
        }
    }
    discard_draft(pool, theme).await?;
    set_draft(pool, theme, &d).await?;
    Ok(Some(d.len()))
}

/// Check a submitted value against the field definition from fields.json.
pub fn validate_value(def: &Value, v: &Value) -> Result<(), String> {
    if v.is_null() {
        return Ok(());
    }
    let ty = def["type"].as_str().unwrap_or("text");
    let ok = match ty {
        "number" => v.is_number(),
        "boolean" => v.is_boolean(),
        "repeater" | "multiselect" | "multi-select" => v.is_array(),
        "object" => v.is_object(),
        "select" => match def["options"].as_array() {
            Some(opts) if !opts.is_empty() => opts.iter().any(|o| o == v || o["value"] == *v),
            _ => v.is_string(),
        },
        _ => v.is_string() || v.is_object(), // text-like (content reference may be an object)
    };
    if !ok {
        return Err(format!("value for {} must be of type {}", def["key"].as_str().unwrap_or("?"), ty));
    }
    if ty == "repeater" {
        if let (Some(items), Some(sub)) = (v.as_array(), def["fields"].as_object()) {
            for item in items {
                let obj = item.as_object().ok_or("repeater items must be objects")?;
                for (k, val) in obj {
                    if let Some(sd) = sub.get(k) {
                        let mut sd = sd.clone();
                        sd["key"] = Value::from(format!("{}.{}", def["key"].as_str().unwrap_or(""), k));
                        validate_value(&sd, val)?;
                    }
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn overlay_and_validate() {
        let mut base = Values::new();
        base.insert("a".into(), json!("1"));
        base.insert("b".into(), json!("2"));
        let mut d = Values::new();
        d.insert("a".into(), json!("x"));
        d.insert("b".into(), Value::Null);
        let o = overlay(base, &d);
        assert_eq!(o["a"], "x");
        assert!(!o.contains_key("b"));

        let def = json!({"key":"f","type":"repeater","fields":{"n":{"type":"number"}}});
        assert!(validate_value(&def, &json!([{"n": 1}])).is_ok());
        assert!(validate_value(&def, &json!([{"n": "x"}])).is_err());
        assert!(validate_value(&def, &json!("no")).is_err());
    }
}
