mod api;
mod config;
mod http;
mod library;
mod lyrics;
mod media;
mod state;

use std::{net::SocketAddr, sync::Arc};

use axum::{
    routing::{get, post},
    Router,
};
use tower_http::{
    services::{ServeDir, ServeFile},
    trace::TraceLayer,
};
use tracing::{info, warn};
use tracing_subscriber::EnvFilter;

use crate::{config::Config, library::Library, state::AppState};

fn main() -> anyhow::Result<()> {
    let worker_threads = std::env::var("MEDIAEND_THREADS")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .filter(|value| *value > 0)
        .unwrap_or(2);
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(worker_threads)
        .enable_all()
        .build()?;
    runtime.block_on(run())
}

async fn run() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("mediaend=info,tower_http=warn")),
        )
        .compact()
        .init();

    let config = Config::from_env();
    if let Err(error) = config.ensure_dirs().await {
        tracing::error!(%error, "failed to create data/cache directories");
        return Err(error.into());
    }

    let (cached_tracks, scanned_at) = library::load_cache(&config).await;
    let library = Library::new(cached_tracks, scanned_at);
    info!(
        tracks = library.stats.tracks,
        music_dir = %config.music_dir.display(),
        "starting mediaend"
    );

    let state = Arc::new(AppState::new(config.clone(), library));
    state.media.cleanup().await;
    state.trigger_scan();

    let api = Router::new()
        .route("/health", get(api::health))
        .route("/status", get(api::status))
        .route("/library", get(api::library))
        .route("/scan", post(api::scan))
        .route("/tracks/:id/stream", get(api::stream))
        .route("/tracks/:id/cover", get(api::cover))
        .route("/tracks/:id/lyrics", get(api::lyrics))
        .fallback(api::api_not_found)
        .with_state(state);

    let index = config.static_dir.join("index.html");
    if !index.is_file() {
        warn!(
            path = %index.display(),
            "frontend build not found; API is running but the web UI will 404"
        );
    }
    let static_files = ServeDir::new(&config.static_dir)
        .append_index_html_on_directories(true)
        .fallback(ServeFile::new(index));

    let app = Router::new()
        .nest("/api", api)
        .fallback_service(static_files)
        .layer(TraceLayer::new_for_http());

    let address = SocketAddr::from(([0, 0, 0, 0], config.port));
    let listener = tokio::net::TcpListener::bind(address).await?;
    info!(%address, "mediaend listening");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut signal) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            signal.recv().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    info!("shutdown signal received");
}
