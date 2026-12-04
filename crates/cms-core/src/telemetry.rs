pub fn init(json: bool) {
    use tracing_subscriber::{fmt, EnvFilter};
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info,sqlx=warn"));
    let b = fmt().with_env_filter(filter);
    let _ = if json { b.json().try_init() } else { b.try_init() };
}
