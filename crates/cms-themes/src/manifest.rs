//! theme.json + route matching.
use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Preload {
    pub op: String,
    #[serde(default, rename = "type")]
    pub ty: Option<String>,
    #[serde(default)]
    pub slug: Option<String>,
    #[serde(default)]
    pub opts: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteSpec {
    pub pattern: String,
    pub page: String,
    #[serde(default)]
    pub preload: Vec<Preload>,
    /// Render ahead of time and cache until content changes.
    #[serde(default, rename = "static")]
    pub is_static: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThemeManifest {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub stylesheets: Vec<String>,
    #[serde(default)]
    pub routes: Vec<RouteSpec>,
    #[serde(default = "default_not_found", rename = "notFound")]
    pub not_found: String,
}

fn default_not_found() -> String {
    "NotFound".into()
}

impl ThemeManifest {
    pub fn parse(text: &str) -> anyhow::Result<Self> {
        let mut m: ThemeManifest = serde_json::from_str(text)?;
        if m.id.is_empty() || !m.id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            anyhow::bail!("invalid theme id {:?}", m.id);
        }
        if m.routes.is_empty() {
            m.routes = default_routes();
        }
        // Most specific first: more static segments, then longer patterns.
        m.routes.sort_by_key(|r| {
            let segs: Vec<&str> = r.pattern.split('/').filter(|s| !s.is_empty()).collect();
            let statics = segs.iter().filter(|s| !s.starts_with(':')).count();
            (std::cmp::Reverse(statics), std::cmp::Reverse(segs.len()))
        });
        Ok(m)
    }

    pub fn match_route(&self, path: &str) -> Option<(&RouteSpec, HashMap<String, String>)> {
        self.routes.iter().find_map(|r| match_pattern(&r.pattern, path).map(|p| (r, p)))
    }
}

pub fn default_routes() -> Vec<RouteSpec> {
    let get = |ty: &str| Preload { op: "get".into(), ty: Some(ty.into()), slug: Some("$slug".into()), opts: None };
    vec![
        RouteSpec { pattern: "/".into(), page: "Home".into(), preload: vec![], is_static: false },
        RouteSpec { pattern: "/blog".into(), page: "Blog".into(), preload: vec![], is_static: true },
        RouteSpec { pattern: "/blog/:slug".into(), page: "Article".into(), preload: vec![get("article")], is_static: true },
        RouteSpec { pattern: "/:slug".into(), page: "Article".into(), preload: vec![get("page")], is_static: false },
    ]
}

/// Match `/blog/:slug` style patterns. Trailing slashes are ignored.
pub fn match_pattern(pattern: &str, path: &str) -> Option<HashMap<String, String>> {
    let p: Vec<&str> = pattern.split('/').filter(|s| !s.is_empty()).collect();
    let u: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    if p.len() != u.len() {
        return None;
    }
    let mut params = HashMap::new();
    for (a, b) in p.iter().zip(u.iter()) {
        if let Some(name) = a.strip_prefix(':') {
            params.insert(name.to_string(), (*b).to_string());
        } else if a != b {
            return None;
        }
    }
    Some(params)
}

/// Replace `$param` strings inside a JSON value.
pub fn substitute(v: &Value, params: &HashMap<String, String>) -> Value {
    match v {
        Value::String(s) => match s.strip_prefix('$') {
            Some(name) => params.get(name).map(|x| json!(x)).unwrap_or(Value::Null),
            None => v.clone(),
        },
        Value::Array(a) => Value::Array(a.iter().map(|x| substitute(x, params)).collect()),
        Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), substitute(x, params))).collect()),
        _ => v.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matching_and_priority() {
        let m = ThemeManifest::parse(r#"{"id":"t","name":"T"}"#).unwrap();
        assert_eq!(m.match_route("/").unwrap().0.page, "Home");
        assert_eq!(m.match_route("/blog").unwrap().0.page, "Blog");
        let (r, p) = m.match_route("/blog/hello/").unwrap();
        assert_eq!(r.page, "Article");
        assert_eq!(p["slug"], "hello");
        let (r, p) = m.match_route("/about").unwrap();
        assert_eq!(r.pattern, "/:slug");
        assert_eq!(p["slug"], "about");
        assert!(m.match_route("/a/b/c").is_none());
    }
}
