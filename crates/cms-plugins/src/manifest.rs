//! plugin.json manifest parsing and capability helpers.
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RuntimeSpec {
    #[serde(default)]
    pub lua: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FrontendSpec {
    #[serde(default)]
    pub components: bool,
    #[serde(default)]
    pub framework: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_main")]
    pub main: String,
    #[serde(default)]
    pub runtime: RuntimeSpec,
    #[serde(default)]
    pub dependencies: Vec<String>,
    #[serde(default)]
    pub permissions: Vec<String>,
    #[serde(default)]
    pub frontend: FrontendSpec,
}

fn default_main() -> String {
    "main.lua".into()
}

/// Known capability names a manifest may request.
pub const KNOWN_CAPABILITIES: &[&str] = &[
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

impl Manifest {
    pub fn load(dir: &Path) -> anyhow::Result<Manifest> {
        let raw = std::fs::read_to_string(dir.join("plugin.json"))?;
        let m: Manifest = serde_json::from_str(&raw)?;
        m.validate()?;
        Ok(m)
    }

    pub fn validate(&self) -> anyhow::Result<()> {
        if !valid_id(&self.id) {
            anyhow::bail!("invalid plugin id '{}': use lowercase letters, digits and '_' (start with a letter, max 32)", self.id);
        }
        if self.main.contains("..") || self.main.starts_with('/') || self.main.contains('\\') {
            anyhow::bail!("invalid main path '{}'", self.main);
        }
        if let Some(v) = &self.runtime.lua {
            if !v.starts_with("5.4") {
                anyhow::bail!("unsupported lua runtime '{}', only 5.4 is supported", v);
            }
        }
        for p in &self.permissions {
            if !KNOWN_CAPABILITIES.contains(&p.as_str()) {
                tracing::warn!(plugin = %self.id, permission = %p, "unknown capability in manifest (ignored)");
            }
        }
        Ok(())
    }

    pub fn capability_set(&self) -> BTreeSet<String> {
        self.permissions.iter().cloned().collect()
    }
}

pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 32
        && id.chars().next().map(|c| c.is_ascii_lowercase()).unwrap_or(false)
        && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ids() {
        assert!(valid_id("ecommerce"));
        assert!(valid_id("a_1"));
        assert!(!valid_id("Bad"));
        assert!(!valid_id("1a"));
        assert!(!valid_id("a-b"));
        assert!(!valid_id(""));
    }
    #[test]
    fn parse() {
        let m: Manifest = serde_json::from_str(r#"{"id":"x","name":"X","version":"1.0.0","permissions":["database.read"]}"#).unwrap();
        assert_eq!(m.main, "main.lua");
        m.validate().unwrap();
    }
}
