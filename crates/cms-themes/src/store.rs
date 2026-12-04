//! Theme field storage: key-value rows in core `theme_settings`
//! (`value` = published, `draft` = unpublished edit) + `theme_revisions` history.
use serde::Serialize;
use serde_json::{Map, Value};
use sqlx::{PgPool, Row};
use uuid::Uuid;

pub type Values = Map<String, Value>;

pub async fn ensure_schema(pool: &PgPool) -> anyhow::Result<()> {
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS theme_revisions (
            id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
            theme      TEXT NOT NULL,
            snapshot   JSONB NOT NULL,
            message    TEXT NOT NULL DEFAULT '',
            created_by UUID,
            created_at TIMESTAMPTZ NOT NULL DEFAULT now()
        )",
    )
    .execute(pool)
    .await?;
    sqlx::query("CREATE INDEX IF NOT EXISTS theme_revisions_theme_idx ON theme_revisions (theme, created_at DESC)")
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn published(pool: &PgPool, theme: &str) -> anyhow::Result<Values> {
    let rows = sqlx::query("SELECT key, value FROM theme_settings WHERE theme = $1 AND value IS NOT NULL")
        .bind(theme)
        .fetch_all(pool)
        .await?;
    Ok(rows.iter().map(|r| (r.get::<String, _>("key"), r.get::<Value, _>("value"))).collect())
}

/// Only the unpublished edits.
pub async fn draft(pool: &PgPool, theme: &str) -> anyhow::Result<Values> {
    let rows = sqlx::query("SELECT key, draft FROM theme_settings WHERE theme = $1 AND draft IS NOT NULL")
        .bind(theme)
        .fetch_all(pool)
        .await?;
    Ok(rows.iter().map(|r| (r.get::<String, _>("key"), r.get::<Value, _>("draft"))).collect())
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

pub async fn effective(pool: &PgPool, theme: &str, use_draft: bool) -> anyhow::Result<Values> {
    let p = published(pool, theme).await?;
    if use_draft {
        Ok(overlay(p, &draft(pool, theme).await?))
    } else {
        Ok(p)
    }
}

pub async fn set_draft(pool: &PgPool, theme: &str, values: &Values) -> anyhow::Result<()> {
    let mut tx = pool.begin().await?;
    for (k, v) in values {
        sqlx::query(
            "INSERT INTO theme_settings (theme, key, draft) VALUES ($1,$2,$3)
             ON CONFLICT (theme, key) DO UPDATE SET draft = EXCLUDED.draft, updated_at = now()",
        )
        .bind(theme)
        .bind(k)
        .bind(v)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn discard_draft(pool: &PgPool, theme: &str) -> anyhow::Result<()> {
    sqlx::query("UPDATE theme_settings SET draft = NULL, updated_at = now() WHERE theme = $1").bind(theme).execute(pool).await?;
    sqlx::query("DELETE FROM theme_settings WHERE theme = $1 AND value IS NULL AND draft IS NULL").bind(theme).execute(pool).await?;
    Ok(())
}

/// Snapshot the resulting published state as a revision, then promote drafts.
pub async fn publish(pool: &PgPool, theme: &str, message: &str, user: Option<Uuid>) -> anyhow::Result<Uuid> {
    let mut tx = pool.begin().await?;
    sqlx::query("UPDATE theme_settings SET value = draft, draft = NULL, updated_at = now() WHERE theme = $1 AND draft IS NOT NULL")
        .bind(theme)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM theme_settings WHERE theme = $1 AND (value IS NULL OR value = 'null'::jsonb)")
        .bind(theme)
        .execute(&mut *tx)
        .await?;
    let rows = sqlx::query("SELECT key, value FROM theme_settings WHERE theme = $1")
        .bind(theme)
        .fetch_all(&mut *tx)
        .await?;
    let snapshot: Values = rows.iter().map(|r| (r.get::<String, _>("key"), r.get::<Value, _>("value"))).collect();
    let id: Uuid = sqlx::query_scalar("INSERT INTO theme_revisions (theme, snapshot, message, created_by) VALUES ($1,$2,$3,$4) RETURNING id")
        .bind(theme)
        .bind(Value::Object(snapshot))
        .bind(message)
        .bind(user)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(id)
}

#[derive(Serialize)]
pub struct Revision {
    pub id: Uuid,
    pub message: String,
    pub created_by: Option<Uuid>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub field_count: usize,
}

pub async fn revisions(pool: &PgPool, theme: &str, limit: i64) -> anyhow::Result<Vec<Revision>> {
    let rows = sqlx::query("SELECT id, message, created_by, created_at, snapshot FROM theme_revisions WHERE theme = $1 ORDER BY created_at DESC LIMIT $2")
        .bind(theme)
        .bind(limit)
        .fetch_all(pool)
        .await?;
    Ok(rows
        .iter()
        .map(|r| Revision {
            id: r.get("id"),
            message: r.get("message"),
            created_by: r.get("created_by"),
            created_at: r.get("created_at"),
            field_count: r.get::<Value, _>("snapshot").as_object().map(|o| o.len()).unwrap_or(0),
        })
        .collect())
}

/// Load a revision into the draft (publish afterwards to make it live).
pub async fn restore_to_draft(pool: &PgPool, theme: &str, revision: Uuid) -> anyhow::Result<Option<usize>> {
    let row = sqlx::query("SELECT snapshot FROM theme_revisions WHERE id = $1 AND theme = $2").bind(revision).bind(theme).fetch_optional(pool).await?;
    let Some(row) = row else { return Ok(None) };
    let snap = match row.get::<Value, _>("snapshot") {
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
