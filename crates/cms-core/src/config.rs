use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    pub bind_addr: String,
    pub data_dir: PathBuf,
    pub plugins_dir: PathBuf,
    pub themes_dir: PathBuf,
    pub admin_dir: PathBuf,
    pub db_max_connections: u32,
    pub session_ttl_hours: i64,
    pub secure_cookies: bool,
    pub max_upload_bytes: usize,
    pub json_logs: bool,
}

fn env_or(k: &str, d: &str) -> String {
    std::env::var(k).ok().filter(|v| !v.is_empty()).unwrap_or_else(|| d.to_string())
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let database_url = std::env::var("DATABASE_URL")
            .map_err(|_| anyhow::anyhow!("DATABASE_URL is required"))?;
        Ok(Self {
            database_url,
            bind_addr: env_or("BIND_ADDR", "0.0.0.0:3000"),
            data_dir: env_or("DATA_DIR", "./data").into(),
            plugins_dir: env_or("PLUGINS_DIR", "./plugins").into(),
            themes_dir: env_or("THEMES_DIR", "./themes").into(),
            admin_dir: env_or("ADMIN_DIR", "./admin/dist").into(),
            db_max_connections: env_or("DB_MAX_CONNECTIONS", "10").parse().unwrap_or(10),
            session_ttl_hours: env_or("SESSION_TTL_HOURS", "168").parse().unwrap_or(168),
            secure_cookies: matches!(env_or("SECURE_COOKIES", "false").as_str(), "1" | "true"),
            max_upload_bytes: env_or("MAX_UPLOAD_BYTES", "26214400").parse().unwrap_or(26_214_400),
            json_logs: env_or("LOG_FORMAT", "text") == "json",
        })
    }

    /// Config with defaults, for tests / embedding.
    pub fn for_database(url: &str) -> Self {
        Self {
            database_url: url.into(),
            bind_addr: "0.0.0.0:3000".into(),
            data_dir: "./data".into(),
            plugins_dir: "./plugins".into(),
            themes_dir: "./themes".into(),
            admin_dir: "./admin/dist".into(),
            db_max_connections: 5,
            session_ttl_hours: 168,
            secure_cookies: false,
            max_upload_bytes: 26_214_400,
            json_logs: false,
        }
    }

    pub fn media_dir(&self) -> PathBuf {
        self.data_dir.join("media")
    }
}
