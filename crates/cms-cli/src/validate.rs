//! Offline validation: plugin.json schema, Lua syntax (mlua/Lua 5.4), permission names.
use anyhow::{Context, Result};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// Capability permissions a plugin manifest may request.
pub const KNOWN_PERMISSIONS: &[&str] = &[
    "database.read",
    "database.write",
    "routes.register",
    "content.register",
    "admin.register",
    "events.subscribe",
    "events.emit",
    "jobs.register",
    "media.read",
    "http.outbound",
    "roles.grant",
];

#[derive(Default)]
pub struct Report {
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

impl Report {
    pub fn ok(&self) -> bool {
        self.errors.is_empty()
    }
    fn err(&mut self, m: impl Into<String>) {
        self.errors.push(m.into());
    }
    fn warn(&mut self, m: impl Into<String>) {
        self.warnings.push(m.into());
    }
}

/// Plugin ids (must match cms-plugins): ^[a-z][a-z0-9_]{0,31}$
pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 32
        && id.as_bytes()[0].is_ascii_lowercase()
        && id.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
}

/// Theme ids also allow `-`.
pub fn valid_theme_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.as_bytes()[0].is_ascii_lowercase()
        && id.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-')
}

fn valid_semver(v: &str) -> bool {
    let core = v.split(['-', '+']).next().unwrap_or("");
    let p: Vec<&str> = core.split('.').collect();
    p.len() == 3 && p.iter().all(|x| !x.is_empty() && x.chars().all(|c| c.is_ascii_digit()))
}

fn valid_perm_name(p: &str) -> bool {
    !p.is_empty()
        && p.split('.').count() >= 2
        && p.split('.').all(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-'))
}

/// Check Lua source compiles under Lua 5.4 (does not execute it).
pub fn lua_syntax(name: &str, src: &str) -> Result<(), String> {
    let lua = mlua::Lua::new();
    lua.load(src).set_name(name).into_function().map(|_| ()).map_err(|e| e.to_string())
}

pub fn validate_manifest(m: &Value, r: &mut Report) {
    let Some(o) = m.as_object() else {
        r.err("plugin.json: root must be an object");
        return;
    };
    for k in ["id", "name", "version", "main"] {
        match o.get(k) {
            Some(Value::String(s)) if !s.is_empty() => {}
            Some(_) => r.err(format!("plugin.json: `{k}` must be a non-empty string")),
            None => r.err(format!("plugin.json: missing required field `{k}`")),
        }
    }
    if let Some(id) = o.get("id").and_then(Value::as_str) {
        if !valid_id(id) {
            r.err(format!("plugin.json: id `{id}` must match ^[a-z][a-z0-9_]{{0,31}}$"));
        }
    }
    if let Some(v) = o.get("version").and_then(Value::as_str) {
        if !valid_semver(v) {
            r.err(format!("plugin.json: version `{v}` is not semver (x.y.z)"));
        }
    }
    if let Some(main) = o.get("main").and_then(Value::as_str) {
        if main.starts_with('/') || main.contains("..") || !main.ends_with(".lua") {
            r.err("plugin.json: `main` must be a relative .lua path inside the plugin");
        }
    }
    if let Some(rt) = o.get("runtime") {
        match rt.get("lua").and_then(Value::as_str) {
            Some("5.4") => {}
            _ => r.err("plugin.json: runtime.lua must be \"5.4\""),
        }
    }
    if let Some(d) = o.get("dependencies") {
        match d {
            Value::Array(a) => {
                for x in a {
                    let ok = x.as_str().is_some_and(valid_id);
                    if !ok {
                        r.err(format!("plugin.json: invalid dependency {x}"));
                    }
                }
            }
            _ => r.err("plugin.json: dependencies must be an array"),
        }
    }
    match o.get("permissions") {
        None => r.warn("plugin.json: no `permissions` declared; the plugin will have no capabilities"),
        Some(Value::Array(a)) => {
            for p in a {
                match p.as_str() {
                    Some(s) if KNOWN_PERMISSIONS.contains(&s) => {}
                    Some(s) => r.err(format!("plugin.json: unknown permission `{s}`")),
                    None => r.err("plugin.json: permissions must be strings"),
                }
            }
        }
        Some(_) => r.err("plugin.json: permissions must be an array"),
    }
    if let Some(f) = o.get("frontend") {
        if !f.is_object() {
            r.err("plugin.json: frontend must be an object");
        } else if let Some(fw) = f.get("framework").and_then(Value::as_str) {
            if fw != "svelte" {
                r.err("plugin.json: frontend.framework must be \"svelte\"");
            }
        }
    }
}

fn lua_files(dir: &Path) -> Vec<PathBuf> {
    walkdir::WalkDir::new(dir)
        .into_iter()
        .filter_entry(|e| e.file_name() != "node_modules")
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().is_some_and(|x| x == "lua"))
        .map(|e| e.into_path())
        .collect()
}

/// Static scan of Lua text for string-literal declarations we can cross-check.
fn scan_lua(src: &str, file: &str, declared: &[String], r: &mut Report, root: &Path) {
    // Forbidden standard libs
    for bad in ["os.execute", "io.open", "io.popen", "os.getenv", "loadfile", "dofile", "debug.", "package.loadlib"] {
        if src.lines().any(|l| {
            let l = l.split("--").next().unwrap_or("");
            l.contains(bad)
        }) {
            r.warn(format!("{file}: uses `{bad}` which is unavailable in the sandbox"));
        }
    }
    // permission = "x.y" strings should be well-formed names
    for line in src.lines() {
        let l = line.split("--").next().unwrap_or("");
        if let Some(i) = l.find("permission") {
            let rest = &l[i + "permission".len()..];
            if let Some(q) = rest.find('"') {
                if rest[..q].trim() == "=" {
                    if let Some(e) = rest[q + 1..].find('"') {
                        let p = &rest[q + 1..q + 1 + e];
                        if !valid_perm_name(p) {
                            r.err(format!("{file}: invalid permission name `{p}` (expected dotted lowercase, e.g. products.read)"));
                        }
                    }
                }
            }
        }
        // component sources must exist
        if let Some(i) = l.find("source = \"") {
            let rest = &l[i + 10..];
            if let Some(e) = rest.find('"') {
                let p = &rest[..e];
                if (p.ends_with(".svelte") || p.ends_with(".js")) && !root.join(p).exists() {
                    r.err(format!("{file}: component source `{p}` does not exist"));
                }
            }
        }
    }
    let uses = |needle: &str| src.contains(needle);
    let need = [
        ("cms.routes.", "routes.register"),
        ("cms.db.", "database.read"),
        ("cms.entities.", "database.write"),
        ("cms.admin.", "admin.register"),
        ("cms.jobs.", "jobs.register"),
        ("cms.events.on", "events.subscribe"),
        ("cms.http.", "http.outbound"),
        ("cms.content_types.", "content.register"),
        ("cms.events.emit", "events.emit"),
    ];
    for (api, perm) in need {
        if uses(api) && !declared.iter().any(|d| d == perm) {
            r.warn(format!("{file}: uses `{api}` but manifest does not declare `{perm}`"));
        }
    }
}

pub fn validate_plugin(dir: &Path) -> Result<(Report, Option<Value>)> {
    let mut r = Report::default();
    let mpath = dir.join("plugin.json");
    let text = match std::fs::read_to_string(&mpath) {
        Ok(t) => t,
        Err(e) => {
            r.err(format!("cannot read {}: {e}", mpath.display()));
            return Ok((r, None));
        }
    };
    let m: Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(e) => {
            r.err(format!("plugin.json: invalid JSON: {e}"));
            return Ok((r, None));
        }
    };
    validate_manifest(&m, &mut r);
    if let Some(id) = m.get("id").and_then(Value::as_str) {
        if let Some(dn) = dir.canonicalize().ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string())) {
            if dn != id {
                r.warn(format!("directory name `{dn}` differs from plugin id `{id}`"));
            }
        }
    }
    let declared: Vec<String> = m
        .get("permissions")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
        .unwrap_or_default();
    if let Some(main) = m.get("main").and_then(Value::as_str) {
        if !dir.join(main).is_file() {
            r.err(format!("main file `{main}` not found"));
        }
    }
    for f in lua_files(dir) {
        let rel = f.strip_prefix(dir).unwrap_or(&f).display().to_string();
        let src = std::fs::read_to_string(&f).with_context(|| format!("reading {rel}"))?;
        if let Err(e) = lua_syntax(&rel, &src) {
            r.err(format!("{rel}: Lua syntax error: {e}"));
        } else if !rel.starts_with("tests") {
            scan_lua(&src, &rel, &declared, &mut r, dir);
        }
    }
    // migrations
    let mig = dir.join("migrations");
    if mig.is_dir() {
        let mut names: Vec<String> = std::fs::read_dir(&mig)?
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| n.ends_with(".sql"))
            .collect();
        names.sort();
        let id = m.get("id").and_then(Value::as_str).unwrap_or("");
        for n in &names {
            let ok = n.len() > 4 && n.chars().take_while(|c| c.is_ascii_digit()).count() >= 3 && n.contains('_');
            if !ok {
                r.err(format!("migrations/{n}: name must look like 001_name.sql"));
            }
            let sql = std::fs::read_to_string(mig.join(n)).unwrap_or_default();
            let low = sql.to_lowercase();
            for kw in ["create table", "alter table", "drop table", "create index", "create unique index"] {
                // every table reference after the keyword must be plugin_<id>_*
                let mut rest = low.as_str();
                while let Some(i) = rest.find(kw) {
                    rest = &rest[i + kw.len()..];
                    let t = rest
                        .trim_start()
                        .trim_start_matches("if not exists")
                        .trim_start_matches("if exists")
                        .trim_start()
                        .trim_start_matches("only ")
                        .split(|c: char| c.is_whitespace() || c == '(')
                        .next()
                        .unwrap_or("");
                    if kw.contains("index") {
                        continue;
                    }
                    if !t.is_empty() && !t.starts_with(&format!("plugin_{id}_")) {
                        r.err(format!("migrations/{n}: table `{t}` must be namespaced `plugin_{id}_*`"));
                    }
                }
            }
        }
        for w in names.windows(2) {
            if w[0][..3] == w[1][..3] {
                r.err(format!("migrations: duplicate sequence number {} / {}", w[0], w[1]));
            }
        }
    }
    Ok((r, Some(m)))
}

pub fn validate_theme(dir: &Path) -> Result<Report> {
    let mut r = Report::default();
    let t = match std::fs::read_to_string(dir.join("theme.json")) {
        Ok(t) => t,
        Err(e) => {
            r.err(format!("cannot read theme.json: {e}"));
            return Ok(r);
        }
    };
    match serde_json::from_str::<Value>(&t) {
        Ok(v) => {
            for k in ["id", "name", "version"] {
                if v.get(k).and_then(Value::as_str).is_none() {
                    r.err(format!("theme.json: missing `{k}`"));
                }
            }
            if let Some(id) = v.get("id").and_then(Value::as_str) {
                if !valid_theme_id(id) {
                    r.err("theme.json: invalid id");
                }
            }
        }
        Err(e) => r.err(format!("theme.json: invalid JSON: {e}")),
    }
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lua_ok_and_bad() {
        assert!(lua_syntax("a", "local x = 1\nreturn x").is_ok());
        assert!(lua_syntax("a", "local = ").is_err());
    }
    #[test]
    fn manifest_checks() {
        let mut r = Report::default();
        validate_manifest(&serde_json::json!({"id":"Bad","name":"x","version":"1","main":"m.lua","permissions":["nope"]}), &mut r);
        assert!(r.errors.len() >= 3);
        let mut r = Report::default();
        validate_manifest(&serde_json::json!({"id":"ok","name":"x","version":"1.0.0","main":"main.lua","permissions":["database.read"]}), &mut r);
        assert!(r.ok());
    }
}
