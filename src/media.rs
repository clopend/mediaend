use std::{
    collections::HashMap,
    ffi::OsStr,
    path::PathBuf,
    process::Stdio,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use anyhow::{bail, Context, Result};
use tokio::{
    io::AsyncReadExt,
    process::Command,
    sync::{Mutex, Semaphore},
    time::timeout,
};
use tracing::{debug, info, warn};

use crate::{config::Config, library::Track};

const TRANSCODE_TIMEOUT: Duration = Duration::from_secs(15 * 60);
const COVER_TIMEOUT: Duration = Duration::from_secs(60);

/// Owns the transcode/cover caches. Concurrency is capped so a container with
/// 1 GB of RAM (and a couple of CPU cores) stays comfortably within budget.
pub struct MediaEngine {
    config: Config,
    transcode_sem: Semaphore,
    cover_sem: Semaphore,
    key_locks: Mutex<HashMap<String, Arc<Mutex<()>>>>,
    evict_lock: Mutex<()>,
}

impl MediaEngine {
    pub fn new(config: Config) -> Self {
        let transcode_jobs = config.transcode_jobs;
        Self {
            config,
            transcode_sem: Semaphore::new(transcode_jobs),
            cover_sem: Semaphore::new(2),
            key_locks: Mutex::new(HashMap::new()),
            evict_lock: Mutex::new(()),
        }
    }

    pub fn cache_paths(&self) -> (PathBuf, PathBuf) {
        (self.config.transcode_dir(), self.config.cover_dir())
    }

    /// Remove abandoned temp files from interrupted runs.
    pub async fn cleanup(&self) {
        let (transcode_dir, cover_dir) = self.cache_paths();
        for dir in [transcode_dir, cover_dir] {
            let Ok(mut entries) = tokio::fs::read_dir(&dir).await else {
                continue;
            };
            while let Ok(Some(entry)) = entries.next_entry().await {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if name.ends_with(".part") || name.ends_with(".tmp.jpg") {
                    let _ = tokio::fs::remove_file(entry.path()).await;
                }
            }
        }
        self.enforce_cache_limit().await;
    }

    /// Return a browser-friendly MP3 for the track, transcoding it on first use.
    pub async fn get_transcoded(&self, track: &Track) -> Result<PathBuf> {
        let bitrate = self.config.transcode_bitrate;
        let key = format!("{}-{}-{}k", track.id, track.mtime, bitrate);
        let output = self.config.transcode_dir().join(format!("{key}.mp3"));
        if tokio::fs::metadata(&output).await.is_ok() {
            return Ok(output);
        }
        if let Some(parent) = output.parent() {
            let _ = tokio::fs::create_dir_all(parent).await;
        }

        let lock = self.lock_for(&key).await;
        let _guard = lock.lock().await;
        if tokio::fs::metadata(&output).await.is_ok() {
            return Ok(output);
        }

        let _permit = self
            .transcode_sem
            .acquire()
            .await
            .context("transcode semaphore closed")?;
        let temp = output.with_extension("mp3.part");
        let _ = tokio::fs::remove_file(&temp).await;

        info!(track = %track.rel, "transcoding to mp3");
        let threads = "2";
        let bitrate_arg = format!("{bitrate}k");
        let input = track.file.as_os_str();
        let result = run_ffmpeg(
            &self.config.ffmpeg,
            &[
                OsStr::new("-nostdin"),
                OsStr::new("-hide_banner"),
                OsStr::new("-loglevel"),
                OsStr::new("error"),
                OsStr::new("-y"),
                OsStr::new("-i"),
                input,
                OsStr::new("-map"),
                OsStr::new("0:a:0"),
                OsStr::new("-vn"),
                OsStr::new("-sn"),
                OsStr::new("-dn"),
                OsStr::new("-map_metadata"),
                OsStr::new("0"),
                OsStr::new("-c:a"),
                OsStr::new("libmp3lame"),
                OsStr::new("-b:a"),
                OsStr::new(&bitrate_arg),
                OsStr::new("-ar"),
                OsStr::new("44100"),
                OsStr::new("-ac"),
                OsStr::new("2"),
                OsStr::new("-id3v2_version"),
                OsStr::new("3"),
                OsStr::new("-threads"),
                OsStr::new(threads),
                OsStr::new("-f"),
                OsStr::new("mp3"),
                temp.as_os_str(),
            ],
            TRANSCODE_TIMEOUT,
        )
        .await;

        if let Err(error) = result {
            let _ = tokio::fs::remove_file(&temp).await;
            return Err(error.context("transcoding failed"));
        }

        tokio::fs::rename(&temp, &output)
            .await
            .context("moving transcoded file into cache")?;
        drop(_permit);
        self.enforce_cache_limit().await;
        Ok(output)
    }

    /// Extract embedded artwork to the cover cache, or return a sidecar image.
    pub async fn get_cover(&self, track: &Track) -> Result<Option<PathBuf>> {
        if let Some(sidecar) = track.sidecar_cover.as_ref().filter(|p| p.is_file()) {
            return Ok(Some(sidecar.clone()));
        }
        if !track.has_cover {
            return Ok(None);
        }

        let key = format!("{}-{}", track.id, track.mtime);
        let output = self.config.cover_dir().join(format!("{key}.jpg"));
        if tokio::fs::metadata(&output).await.is_ok() {
            return Ok(Some(output));
        }
        let _ = tokio::fs::create_dir_all(self.config.cover_dir()).await;

        let lock = self.lock_for(&key).await;
        let _guard = lock.lock().await;
        if tokio::fs::metadata(&output).await.is_ok() {
            return Ok(Some(output));
        }

        let _permit = self
            .cover_sem
            .acquire()
            .await
            .context("cover semaphore closed")?;
        let temp = self.config.cover_dir().join(format!("{key}.tmp.jpg"));
        let _ = tokio::fs::remove_file(&temp).await;

        let result = run_ffmpeg(
            &self.config.ffmpeg,
            &[
                OsStr::new("-nostdin"),
                OsStr::new("-hide_banner"),
                OsStr::new("-loglevel"),
                OsStr::new("error"),
                OsStr::new("-y"),
                OsStr::new("-i"),
                track.file.as_os_str(),
                OsStr::new("-map"),
                OsStr::new("0:v:0"),
                OsStr::new("-an"),
                OsStr::new("-frames:v"),
                OsStr::new("1"),
                OsStr::new("-vf"),
                OsStr::new("scale=800:-2:force_original_aspect_ratio=decrease"),
                OsStr::new("-c:v"),
                OsStr::new("mjpeg"),
                OsStr::new("-q:v"),
                OsStr::new("3"),
                OsStr::new("-f"),
                OsStr::new("image2"),
                temp.as_os_str(),
            ],
            COVER_TIMEOUT,
        )
        .await;

        if let Err(error) = result {
            let _ = tokio::fs::remove_file(&temp).await;
            debug!(track = %track.rel, %error, "no extractable cover art");
            return Ok(None);
        }

        tokio::fs::rename(&temp, &output)
            .await
            .context("moving cover into cache")?;
        drop(_permit);
        self.enforce_cache_limit().await;
        Ok(Some(output))
    }

    async fn lock_for(&self, key: &str) -> Arc<Mutex<()>> {
        self.key_locks
            .lock()
            .await
            .entry(key.to_string())
            .or_insert_with(|| Arc::new(Mutex::new(())))
            .clone()
    }

    /// Simple size-based cache eviction: oldest files go first until we are
    /// back under 90% of the configured limit.
    pub async fn enforce_cache_limit(&self) {
        let _guard = self.evict_lock.lock().await;
        let max = self.config.cache_max_bytes;
        if max == 0 {
            return;
        }

        let mut entries: Vec<(PathBuf, u64, SystemTime)> = Vec::new();
        let mut total = 0u64;
        let (transcode_dir, cover_dir) = self.cache_paths();
        for dir in [transcode_dir, cover_dir] {
            let Ok(mut read_dir) = tokio::fs::read_dir(&dir).await else {
                continue;
            };
            while let Ok(Some(entry)) = read_dir.next_entry().await {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if name.ends_with(".part") || name.ends_with(".tmp.jpg") {
                    continue;
                }
                let Ok(metadata) = entry.metadata().await else {
                    continue;
                };
                if !metadata.is_file() {
                    continue;
                }
                total += metadata.len();
                entries.push((
                    entry.path(),
                    metadata.len(),
                    metadata.modified().unwrap_or(UNIX_EPOCH),
                ));
            }
        }

        if total <= max {
            return;
        }
        entries.sort_by_key(|(_, _, mtime)| *mtime);
        let target = max / 10 * 9;
        let mut removed = 0u64;
        for (path, len, _) in entries {
            if total <= target {
                break;
            }
            if tokio::fs::remove_file(&path).await.is_ok() {
                total = total.saturating_sub(len);
                removed += 1;
            }
        }
        if removed > 0 {
            info!(
                removed,
                remaining_mb = total / 1024 / 1024,
                "evicted transcode cache entries"
            );
        }
    }
}

async fn run_ffmpeg(ffmpeg: &str, args: &[&OsStr], limit: Duration) -> Result<()> {
    let mut child = Command::new(ffmpeg)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("failed to start {ffmpeg}"))?;

    let mut stderr = child.stderr.take().expect("stderr is piped");
    let stderr_task = tokio::spawn(async move {
        let mut buffer = Vec::new();
        let _ = stderr.read_to_end(&mut buffer).await;
        buffer
    });

    match timeout(limit, child.wait()).await {
        Ok(status) => {
            let status = status.context("waiting for ffmpeg")?;
            let stderr = stderr_task.await.unwrap_or_default();
            if !status.success() {
                let message = String::from_utf8_lossy(&stderr);
                let message = message.trim();
                warn!(%status, stderr = %message, "ffmpeg failed");
                bail!(
                    "ffmpeg exited with {}: {}",
                    status,
                    if message.is_empty() {
                        "unknown error"
                    } else {
                        message
                    }
                );
            }
            Ok(())
        }
        Err(_) => {
            let _ = child.kill().await;
            let _ = child.wait().await;
            let _ = stderr_task.await;
            bail!("ffmpeg timed out after {}s", limit.as_secs());
        }
    }
}
