use cms_core::{jobs::JobRunner, AppState, Config};
use tower_http::{services::{ServeDir, ServeFile}, trace::TraceLayer};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let config = Config::from_env()?;
    cms_core::telemetry::init(config.json_logs);
    std::fs::create_dir_all(config.media_dir())?;
    // Uploaded plugins and themes live under DATA_DIR; leftovers of interrupted uploads are dropped.
    let _ = std::fs::remove_dir_all(config.tmp_dir());
    for dir in [config.plugins_dir(), config.themes_dir(), config.tmp_dir()] {
        std::fs::create_dir_all(dir)?;
    }

    let pool = cms_core::connect(&config).await?;
    cms_core::run_migrations(&pool).await?;
    cms_core::ensure_admin(&pool).await?;
    if std::env::args().nth(1).as_deref() == Some("migrate") {
        tracing::info!("migrations applied");
        return Ok(());
    }
    let bind = config.bind_addr.clone();
    let admin_dir = config.admin_dir.clone();
    let state = AppState::new(pool, config);

    let runner = JobRunner::new(state.clone());
    let mut app = cms_core::router(state.clone());

    // ---- extension crates (see feature wiring in Cargo.toml) ----
    #[cfg(feature = "plugins")]
    {
        let pm = cms_plugins::PluginManager::new(state.clone()).await;
        app = app.merge(pm.router());
        pm.start();
    }

    // Plugin-provided admin assets: /plugin-assets/<id>/<path> -> <DATA_DIR>/plugins/<id>/assets/<path>
    {
        let plugins_dir = state.config.plugins_dir();
        app = app.route(
            "/plugin-assets/:id/*path",
            axum::routing::get(move |axum::extract::Path((id, path)): axum::extract::Path<(String, String)>| {
                let base = std::path::PathBuf::from(&plugins_dir).join(&id).join("assets");
                async move {
                    use axum::response::IntoResponse;
                    if id.contains("..") || id.contains('/') || path.split('/').any(|s| s == "..") {
                        return axum::http::StatusCode::BAD_REQUEST.into_response();
                    }
                    match tokio::fs::read(base.join(&path)).await {
                        Ok(b) => {
                            let ct = if path.ends_with(".js") { "text/javascript" } else if path.ends_with(".css") { "text/css" } else { "application/octet-stream" };
                            ([(axum::http::header::CONTENT_TYPE, ct)], b).into_response()
                        }
                        Err(_) => axum::http::StatusCode::NOT_FOUND.into_response(),
                    }
                }
            }),
        );
    }

    // Admin SPA at /admin (SPA fallback to index.html).
    let index = admin_dir.join("index.html");
    app = app.nest_service("/admin", ServeDir::new(&admin_dir).fallback(ServeFile::new(index)));

    #[cfg(feature = "themes")]
    {
        let tm = cms_themes::ThemeManager::new(state.clone());
        app = app.merge(tm.router());
    }

    runner.spawn();
    let app = app.layer(TraceLayer::new_for_http());

    let listener = tokio::net::TcpListener::bind(&bind).await?;
    tracing::info!("fuse listening on http://{bind}");
    axum::serve(listener, app).with_graceful_shutdown(shutdown()).await?;
    Ok(())
}

async fn shutdown() {
    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("shutting down");
}
