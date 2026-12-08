use std::{
    env,
    path::{Path, PathBuf},
};

/// Runtime configuration, entirely driven by environment variables so the
/// container stays a single deployable unit.
#[derive(Debug, Clone)]
pub struct Config {
    pub music_dir: PathBuf,
    pub data_dir: PathBuf,
    pub static_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub port: u16,
    pub cache_max_bytes: u64,
    pub transcode_jobs: usize,
    pub scan_jobs: usize,
    pub transcode_bitrate: u32,
    pub ffmpeg: String,
    pub ffprobe: String,
}

impl Config {
    pub fn from_env() -> Self {
        let data_dir = path_from_env("MEDIAEND_DATA_DIR", "./data");
        let music_dir = path_from_env("MEDIAEND_MUSIC_DIR", "./music");
        let static_dir = path_from_env("MEDIAEND_STATIC_DIR", "./frontend/dist");
        let cache_dir = env::var_os("MEDIAEND_CACHE_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| data_dir.join("cache"));

        Self {
            music_dir,
            cache_dir,
            data_dir,
            static_dir,
            port: env_parse("MEDIAEND_PORT", 8080),
            cache_max_bytes: env_parse::<u64>("MEDIAEND_CACHE_MAX_MB", 4096) * 1024 * 1024,
            transcode_jobs: env_parse::<usize>("MEDIAEND_TRANSCODE_JOBS", 2).max(1),
            scan_jobs: env_parse::<usize>("MEDIAEND_SCAN_JOBS", 4).max(1),
            transcode_bitrate: env_parse::<u32>("MEDIAEND_TRANSCODE_BITRATE", 192).clamp(64, 320),
            ffmpeg: env::var("MEDIAEND_FFMPEG").unwrap_or_else(|_| "ffmpeg".into()),
            ffprobe: env::var("MEDIAEND_FFPROBE").unwrap_or_else(|_| "ffprobe".into()),
        }
    }

    pub fn library_cache_path(&self) -> PathBuf {
        self.data_dir.join("library.json")
    }

    pub fn transcode_dir(&self) -> PathBuf {
        self.cache_dir.join("transcode")
    }

    pub fn cover_dir(&self) -> PathBuf {
        self.cache_dir.join("covers")
    }

    pub async fn ensure_dirs(&self) -> std::io::Result<()> {
        tokio::fs::create_dir_all(&self.data_dir).await?;
        tokio::fs::create_dir_all(self.transcode_dir()).await?;
        tokio::fs::create_dir_all(self.cover_dir()).await?;
        Ok(())
    }
}

fn path_from_env(key: &str, default: impl AsRef<Path>) -> PathBuf {
    env::var_os(key)
        .map(PathBuf::from)
        .unwrap_or_else(|| default.as_ref().to_path_buf())
}

fn env_parse<T: std::str::FromStr>(key: &str, default: T) -> T {
    env::var(key)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}
