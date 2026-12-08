use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{SystemTime, UNIX_EPOCH},
};

use tokio::sync::{Mutex, RwLock};
use tracing::{error, info};

use crate::{config::Config, library::Library, media::MediaEngine};

pub type SharedState = Arc<AppState>;

pub struct AppState {
    pub config: Config,
    pub library: RwLock<Library>,
    pub media: MediaEngine,
    pub scanning: AtomicBool,
    scan_lock: Mutex<()>,
    pub started_at: u64,
}

impl AppState {
    pub fn new(config: Config, library: Library) -> Self {
        let media = MediaEngine::new(config.clone());
        Self {
            config,
            library: RwLock::new(library),
            media,
            scanning: AtomicBool::new(false),
            scan_lock: Mutex::new(()),
            started_at: now_secs(),
        }
    }

    pub fn is_scanning(&self) -> bool {
        self.scanning.load(Ordering::Relaxed)
    }

    /// Kick off a background scan. Returns false when one is already running.
    pub fn trigger_scan(self: &Arc<Self>) -> bool {
        if self.scanning.swap(true, Ordering::SeqCst) {
            return false;
        }
        let state = Arc::clone(self);
        tokio::spawn(async move {
            let _guard = state.scan_lock.lock().await;
            match crate::library::scan_library(&state.config).await {
                Ok(tracks) => {
                    let scanned_at = now_secs();
                    let library = Library::new(tracks, scanned_at);
                    info!(
                        tracks = library.stats.tracks,
                        total_mb = library.stats.total_bytes / 1024 / 1024,
                        "library updated"
                    );
                    *state.library.write().await = library;
                }
                Err(error) => {
                    error!(%error, "library scan failed; keeping previous library");
                }
            }
            state.scanning.store(false, Ordering::SeqCst);
        });
        true
    }
}

pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}
