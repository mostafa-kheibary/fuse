//! Plugin SQL migrations: namespacing validation + application tracked in `plugin_migrations`.
use anyhow::{anyhow, bail, Result};
use regex::Regex;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use std::path::Path;
use std::sync::OnceLock;

fn strip_comments(sql: &str) -> String {
    let mut out = String::with_capacity(sql.len());
    let b: Vec<char> = sql.chars().collect();
    let mut i = 0;
    while i < b.len() {
        if b[i] == '-' && i + 1 < b.len() && b[i + 1] == '-' {
            while i < b.len() && b[i] != '\n' {
                i += 1;
            }
        } else if b[i] == '/' && i + 1 < b.len() && b[i + 1] == '*' {
            i += 2;
            while i + 1 < b.len() && !(b[i] == '*' && b[i + 1] == '/') {
                i += 1;
            }
            i += 2;
            out.push(' ');
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    out
}

fn norm(ident: &str) -> String {
    let t = ident.trim().trim_end_matches(['(', ';', ',']).replace('"', "").to_lowercase();
    t.strip_prefix("public.").unwrap_or(&t).to_string()
}

/// Best-effort static check that a migration only touches `plugin_<id>_*` objects.
/// (The real isolation boundary for untrusted plugins is a restricted DB role.)
pub fn validate_migration_sql(plugin_id: &str, sql: &str) -> Result<()> {
    static FORBIDDEN: OnceLock<Regex> = OnceLock::new();
    static DDL: OnceLock<Regex> = OnceLock::new();
    static INDEX: OnceLock<Regex> = OnceLock::new();
    static DML: OnceLock<Regex> = OnceLock::new();
    static DROPLIST: OnceLock<Regex> = OnceLock::new();
    let forbidden = FORBIDDEN.get_or_init(|| {
        Regex::new(r"(?i)\b(copy|grant|revoke|create\s+extension|create\s+role|create\s+user|alter\s+role|alter\s+user|alter\s+system|set\s+role|set\s+session|create\s+schema|drop\s+schema|alter\s+schema|pg_read_file|pg_ls_dir|lo_import|lo_export|dblink|do\s+\$|create\s+database|drop\s+database|vacuum|listen|notify|set\s+search_path|truncate)\b").unwrap()
    });
    let ddl = DDL.get_or_init(|| {
        Regex::new(r#"(?i)\b(?:create|alter|drop)\s+(?:or\s+replace\s+)?(?:unlogged\s+|temp\s+|temporary\s+|materialized\s+)?(?:table|view|sequence|type|function|trigger|domain)\s+(?:concurrently\s+)?(?:if\s+(?:not\s+)?exists\s+)?(?:only\s+)?("?[\w.]+"?)"#).unwrap()
    });
    let index = INDEX.get_or_init(|| {
        Regex::new(r#"(?i)\bindex\s+(?:concurrently\s+)?(?:if\s+(?:not\s+)?exists\s+)?("?[\w.]+"?)(?:\s+on\s+(?:only\s+)?("?[\w.]+"?))?"#).unwrap()
    });
    let dml = DML.get_or_init(|| Regex::new(r#"(?i)\b(?:from|join|into|update)\s+(?:only\s+)?("?[\w.]+"?)"#).unwrap());
    let droplist = DROPLIST.get_or_init(|| Regex::new(r"(?i)\bdrop\s+(?:table|view|sequence|index|type)\s+(?:if\s+exists\s+)?[\w.\x22]+\s*,").unwrap());

    let clean = strip_comments(sql);
    let prefix = format!("plugin_{plugin_id}_");
    if let Some(m) = forbidden.find(&clean) {
        bail!("statement not allowed in plugin migrations: '{}'", m.as_str());
    }
    if droplist.is_match(&clean) {
        bail!("DROP with multiple targets is not allowed; use one statement per object");
    }
    let check = |name: &str| -> Result<()> {
        let n = norm(name);
        if n.starts_with(&prefix) {
            Ok(())
        } else {
            Err(anyhow!("object '{n}' is outside the plugin namespace '{prefix}*'"))
        }
    };
    for c in ddl.captures_iter(&clean) {
        check(&c[1])?;
    }
    for c in index.captures_iter(&clean) {
        check(&c[1])?;
        if let Some(t) = c.get(2) {
            check(t.as_str())?;
        }
    }
    for c in dml.captures_iter(&clean) {
        let n = norm(&c[1]);
        // allow things like `FROM (` / functions (regex requires a word), EXTRACT(.. FROM col) is rare.
        if n.contains('.') && !n.starts_with(&prefix) {
            bail!("object '{n}' is outside the plugin namespace");
        }
        if !n.starts_with(&prefix) && !matches!(n.as_str(), "excluded" | "cascade" | "restrict" | "no" | "set" | "lateral" | "unnest" | "generate_series" | "now") {
            bail!("object '{n}' is outside the plugin namespace '{prefix}*'");
        }
    }
    Ok(())
}

/// List `*.sql` files in `<plugin>/migrations` sorted by name.
pub fn list_migrations(dir: &Path) -> Result<Vec<(String, String)>> {
    let mdir = dir.join("migrations");
    if !mdir.is_dir() {
        return Ok(vec![]);
    }
    let mut files: Vec<_> = std::fs::read_dir(&mdir)?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().map(|e| e == "sql").unwrap_or(false))
        .collect();
    files.sort();
    let mut out = Vec::new();
    for f in files {
        let name = f.file_name().unwrap().to_string_lossy().to_string();
        out.push((name, std::fs::read_to_string(&f)?));
    }
    Ok(out)
}

async fn run_one(pool: &PgPool, plugin_id: &str, name: &str, sql: &str) -> Result<()> {
    if !name.chars().all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c)) {
        bail!("invalid migration file name '{name}'");
    }
    // A multi-statement simple query runs in one implicit transaction, so the migration and its
    // bookkeeping row commit (or roll back) together.
    let script = format!("{sql}\n;\nINSERT INTO plugin_migrations (plugin_id, name) VALUES ('{plugin_id}', '{name}');");
    sqlx::raw_sql(&script).execute(pool).await.map_err(|e| anyhow!("migration {name} failed: {e}"))?;
    Ok(())
}

/// Apply pending migrations in order, each in its own transaction. Returns applied names.
pub async fn apply(pool: &PgPool, plugin_id: &str, dir: &Path) -> Result<Vec<String>> {
    let migrations = list_migrations(dir)?;
    for (name, sql) in &migrations {
        validate_migration_sql(plugin_id, sql).map_err(|e| anyhow!("migration {name}: {e}"))?;
    }
    let done: Vec<(String,)> = sqlx::query_as("SELECT name FROM plugin_migrations WHERE plugin_id = $1").bind(plugin_id).fetch_all(pool).await?;
    let done: std::collections::HashSet<String> = done.into_iter().map(|r| r.0).collect();
    let mut applied = Vec::new();
    for (name, sql) in migrations {
        if done.contains(&name) {
            continue;
        }
        run_one(pool, plugin_id, &name, &sql).await?;
        tracing::info!(plugin = plugin_id, migration = %name, sum = %hex::encode(&Sha256::digest(sql.as_bytes())[..6]), "applied plugin migration");
        applied.push(name);
    }
    Ok(applied)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_namespaced() {
        let sql = "-- comment\nCREATE TABLE IF NOT EXISTS plugin_shop_products (id uuid primary key, user_id uuid references users(id));\nCREATE UNIQUE INDEX IF NOT EXISTS plugin_shop_products_idx ON plugin_shop_products (id);\nINSERT INTO plugin_shop_products (id) VALUES (gen_random_uuid());";
        validate_migration_sql("shop", sql).unwrap();
    }
    #[test]
    fn rejects_core_tables() {
        assert!(validate_migration_sql("shop", "DROP TABLE users;").is_err());
        assert!(validate_migration_sql("shop", "CREATE TABLE other (id int);").is_err());
        assert!(validate_migration_sql("shop", "ALTER TABLE content ADD COLUMN x int;").is_err());
        assert!(validate_migration_sql("shop", "INSERT INTO plugin_shop_a SELECT * FROM users;").is_err());
        assert!(validate_migration_sql("shop", "CREATE INDEX i ON plugin_shop_a (x);").is_err());
        assert!(validate_migration_sql("shop", "DROP TABLE plugin_shop_a, users;").is_err());
        assert!(validate_migration_sql("shop", "GRANT ALL ON plugin_shop_a TO public;").is_err());
        assert!(validate_migration_sql("shop", "UPDATE sessions SET x=1;").is_err());
        assert!(validate_migration_sql("shop", "CREATE TABLE plugin_other_x (id int);").is_err());
    }
}
