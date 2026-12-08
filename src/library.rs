use std::{
    collections::{HashMap, HashSet, VecDeque},
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use serde::{Deserialize, Serialize};
use tokio::{process::Command, sync::Mutex, time::timeout};
use tracing::{debug, info, warn};
use walkdir::WalkDir;

use crate::config::Config;

const CACHE_VERSION: u32 = 2;
const PROBE_TIMEOUT: Duration = Duration::from_secs(30);

pub const AUDIO_EXTENSIONS: &[&str] = &[
    "mp3", "flac", "wav", "wave", "ogg", "oga", "opus", "m4a", "m4b", "mp4", "aac", "wma", "ape",
    "aiff", "aif", "aifc", "alac", "mpc", "dsf", "dff", "wv", "tta", "ac3", "dts", "mka", "webm",
    "weba",
];

const COVER_NAMES: &[&str] = &[
    "cover.jpg",
    "cover.jpeg",
    "folder.jpg",
    "folder.jpeg",
    "front.jpg",
    "front.jpeg",
    "album.jpg",
    "album.jpeg",
    "cover.png",
    "folder.png",
    "front.png",
    "album.png",
    "cover.webp",
];

/// A track exposed to the frontend. Heavy/private fields are skipped during
/// serialization.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub track_no: Option<u32>,
    pub year: Option<String>,
    pub genre: Option<String>,
    pub duration: f64,
    pub format: String,
    pub codec: String,
    pub size: u64,
    pub mtime: u64,
    /// True when the browser can almost certainly play the original file.
    pub direct: bool,
    pub has_cover: bool,
    pub has_lyrics: bool,
    #[serde(skip)]
    pub rel: String,
    #[serde(skip)]
    pub file: PathBuf,
    #[serde(skip)]
    pub sidecar_cover: Option<PathBuf>,
    #[serde(skip)]
    pub embedded_lyrics: Option<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LibraryStats {
    pub tracks: usize,
    pub artists: usize,
    pub albums: usize,
    pub total_bytes: u64,
    pub total_duration: f64,
}

#[derive(Debug, Default)]
pub struct Library {
    pub tracks: Vec<Arc<Track>>,
    pub by_id: HashMap<String, Arc<Track>>,
    pub scanned_at: u64,
    pub stats: LibraryStats,
}

impl Library {
    pub fn new(tracks: Vec<Track>, scanned_at: u64) -> Self {
        let mut tracks: Vec<Arc<Track>> = tracks.into_iter().map(Arc::new).collect();
        tracks.sort_by(|a, b| {
            a.title
                .to_lowercase()
                .cmp(&b.title.to_lowercase())
                .then_with(|| a.rel.cmp(&b.rel))
        });

        let mut artists = HashSet::new();
        let mut albums = HashSet::new();
        let mut total_bytes = 0u64;
        let mut total_duration = 0f64;
        let mut by_id = HashMap::with_capacity(tracks.len());

        for track in &tracks {
            artists.insert(
                track
                    .artist
                    .clone()
                    .unwrap_or_else(|| "未知艺术家".to_string()),
            );
            albums.insert((
                track.album.clone().unwrap_or_default(),
                track.album_artist.clone().unwrap_or_default(),
            ));
            total_bytes += track.size;
            total_duration += track.duration;
            by_id.insert(track.id.clone(), Arc::clone(track));
        }

        Self {
            stats: LibraryStats {
                tracks: tracks.len(),
                artists: artists.len(),
                albums: albums.len(),
                total_bytes,
                total_duration,
            },
            tracks,
            by_id,
            scanned_at,
        }
    }

    pub fn get(&self, id: &str) -> Option<Arc<Track>> {
        self.by_id.get(id).cloned()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
struct CachedTrack {
    rel: String,
    mtime: u64,
    size: u64,
    title: String,
    artist: Option<String>,
    album: Option<String>,
    album_artist: Option<String>,
    track_no: Option<u32>,
    year: Option<String>,
    genre: Option<String>,
    duration: f64,
    format: String,
    codec: String,
    direct: bool,
    has_cover: bool,
    embedded_lyrics: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct CacheFile {
    version: u32,
    scanned_at: u64,
    tracks: Vec<CachedTrack>,
}

struct FileEntry {
    rel: String,
    path: PathBuf,
    size: u64,
    mtime: u64,
}

#[derive(Debug, Deserialize)]
struct FfprobeOutput {
    #[serde(default)]
    format: Option<FfprobeFormat>,
    #[serde(default)]
    streams: Vec<FfprobeStream>,
}

#[derive(Debug, Deserialize)]
struct FfprobeFormat {
    #[serde(default)]
    duration: Option<String>,
    #[serde(default)]
    tags: Option<HashMap<String, String>>,
}

#[derive(Debug, Deserialize)]
struct FfprobeStream {
    #[serde(default)]
    codec_name: Option<String>,
    #[serde(default)]
    codec_type: Option<String>,
    #[serde(default)]
    duration: Option<String>,
    #[serde(default)]
    disposition: Option<HashMap<String, serde_json::Value>>,
}

/// Load the on-disk metadata cache. Missing or invalid caches simply produce an
/// empty library; the background scan will fill it in.
pub async fn load_cache(config: &Config) -> (Vec<Track>, u64) {
    let path = config.library_cache_path();
    let data = match tokio::fs::read(&path).await {
        Ok(data) => data,
        Err(_) => return (Vec::new(), 0),
    };

    let parsed: CacheFile = match serde_json::from_slice(&data) {
        Ok(parsed) => parsed,
        Err(error) => {
            warn!(%error, "ignoring corrupt library cache");
            return (Vec::new(), 0);
        }
    };

    if parsed.version != CACHE_VERSION {
        return (Vec::new(), 0);
    }

    let tracks = parsed
        .tracks
        .into_iter()
        .filter_map(|cached| cached_to_track(config, cached))
        .collect();
    (tracks, parsed.scanned_at)
}

/// Walk the music directory and (re)probe changed files. Unchanged files reuse
/// the cached metadata, which keeps rescans of large libraries cheap.
pub async fn scan_library(config: &Config) -> Result<Vec<Track>> {
    let root = config.music_dir.clone();
    if !root.is_dir() {
        anyhow::bail!("music directory {} does not exist", root.display());
    }

    let files = tokio::task::spawn_blocking(move || collect_files(&root))
        .await
        .context("file walk panicked")?;
    info!(files = files.len(), "scanning music library");

    let cached = load_cache_file(config).await;
    let cached: Arc<HashMap<String, CachedTrack>> =
        Arc::new(cached.into_iter().map(|c| (c.rel.clone(), c)).collect());
    let queue = Arc::new(Mutex::new(VecDeque::from(files)));
    let results = Arc::new(Mutex::new(Vec::new()));

    let mut workers = Vec::new();
    for _ in 0..config.scan_jobs {
        let queue = Arc::clone(&queue);
        let results = Arc::clone(&results);
        let cached = Arc::clone(&cached);
        let config = config.clone();
        workers.push(tokio::spawn(async move {
            loop {
                let entry = queue.lock().await.pop_front();
                let Some(entry) = entry else { break };
                let track = match cached
                    .get(&entry.rel)
                    .filter(|c| c.size == entry.size && c.mtime == entry.mtime)
                {
                    Some(cached) => reuse_cached(&config, &entry, cached),
                    None => probe_entry(&config, &entry).await,
                };
                results.lock().await.push(track);
            }
        }));
    }
    for worker in workers {
        let _ = worker.await;
    }

    let tracks = match Arc::try_unwrap(results) {
        Ok(lock) => lock.into_inner(),
        Err(shared) => shared.lock().await.clone(),
    };

    let scanned_at = now_secs();
    save_cache(config, &tracks, scanned_at).await;
    info!(tracks = tracks.len(), "library scan finished");
    Ok(tracks)
}

fn collect_files(root: &Path) -> Vec<FileEntry> {
    let extensions: HashSet<&str> = AUDIO_EXTENSIONS.iter().copied().collect();
    let root = root.to_path_buf();
    WalkDir::new(&root)
        .follow_links(false)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_file())
        .filter_map(|entry| {
            let ext = entry.path().extension()?.to_str()?.to_ascii_lowercase();
            if !extensions.contains(ext.as_str()) {
                return None;
            }
            let metadata = entry.metadata().ok()?;
            let rel = entry
                .path()
                .strip_prefix(&root)
                .ok()?
                .components()
                .map(|c| c.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/");
            Some(FileEntry {
                rel,
                path: entry.path().to_path_buf(),
                size: metadata.len(),
                mtime: metadata
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_secs())
                    .unwrap_or(0),
            })
        })
        .collect()
}

fn reuse_cached(config: &Config, entry: &FileEntry, cached: &CachedTrack) -> Track {
    let mut track = cached_to_track(
        config,
        CachedTrack {
            rel: entry.rel.clone(),
            mtime: entry.mtime,
            size: entry.size,
            ..cached.clone()
        },
    )
    .expect("cached entry always converts");
    track.file = entry.path.clone();
    track
}

async fn probe_entry(config: &Config, entry: &FileEntry) -> Track {
    let ext = entry
        .path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let probe = match run_ffprobe(&config.ffprobe, &entry.path).await {
        Ok(probe) => Some(probe),
        Err(error) => {
            debug!(path = %entry.path.display(), %error, "ffprobe failed; using filename metadata");
            None
        }
    };

    let mut title = fallback_title(&entry.path);
    let mut artist = None;
    let mut album = None;
    let mut album_artist = None;
    let mut track_no = None;
    let mut year = None;
    let mut genre = None;
    let mut duration = 0.0;
    let mut codec = String::new();
    let mut has_cover = false;
    let mut embedded_lyrics = None;

    if let Some(probe) = &probe {
        if let Some(format) = &probe.format {
            let tags = format.tags.as_ref();
            if let Some(value) = tag(tags, "title") {
                title = value.to_string();
            }
            artist = tag(tags, "artist").map(str::to_string);
            album = tag(tags, "album").map(str::to_string);
            album_artist = tag(tags, "album_artist")
                .or_else(|| tag(tags, "albumartist"))
                .map(str::to_string);
            track_no = tag(tags, "track").and_then(parse_track_no);
            year = tag(tags, "date")
                .or_else(|| tag(tags, "year"))
                .and_then(parse_year);
            genre = tag(tags, "genre").map(str::to_string);
            duration = format
                .duration
                .as_deref()
                .and_then(|d| d.parse::<f64>().ok())
                .unwrap_or_default();
            embedded_lyrics = tag_any(
                tags,
                &[
                    "lyrics",
                    "unsyncedlyrics",
                    "syncedlyrics",
                    "unsynced_lyrics",
                ],
            )
            .map(str::to_string);
        }

        for stream in &probe.streams {
            if stream.codec_type.as_deref().is_some_and(|t| t == "audio") && codec.is_empty() {
                codec = stream.codec_name.clone().unwrap_or_default();
                if duration <= 0.0 {
                    duration = stream
                        .duration
                        .as_deref()
                        .and_then(|d| d.parse::<f64>().ok())
                        .unwrap_or_default();
                }
            }
            if stream.codec_type.as_deref().is_some_and(|t| t == "video")
                && stream
                    .disposition
                    .as_ref()
                    .and_then(|d| d.get("attached_pic"))
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0)
                    == 1
            {
                has_cover = true;
            }
        }
    }

    // Folder artwork is a common companion for files without embedded covers.
    let sidecar_cover = entry.path.parent().and_then(find_cover_file);
    if sidecar_cover.is_some() {
        has_cover = true;
    }

    if artist.is_none() || album.is_none() {
        let (path_artist, path_album) = path_fallbacks(config, &entry.rel);
        if artist.is_none() {
            artist = path_artist;
        }
        if album.is_none() {
            album = path_album;
        }
    }

    let direct = is_direct_playable(&ext, &codec);
    let has_lyrics = find_lrc(&entry.path).is_some()
        || embedded_lyrics
            .as_deref()
            .is_some_and(|lyrics| !lyrics.trim().is_empty());

    Track {
        id: track_id(&entry.rel),
        title,
        artist,
        album,
        album_artist,
        track_no,
        year,
        genre,
        duration,
        format: ext.to_ascii_uppercase(),
        codec,
        size: entry.size,
        mtime: entry.mtime,
        direct,
        has_cover,
        has_lyrics,
        rel: entry.rel.clone(),
        file: entry.path.clone(),
        sidecar_cover,
        embedded_lyrics,
    }
}

fn cached_to_track(config: &Config, cached: CachedTrack) -> Option<Track> {
    if cached.rel.is_empty() {
        return None;
    }
    let file = config.music_dir.join(&cached.rel);
    let sidecar_cover = file.parent().and_then(find_cover_file);
    let has_lyrics = find_lrc(&file).is_some()
        || cached
            .embedded_lyrics
            .as_deref()
            .is_some_and(|lyrics| !lyrics.trim().is_empty());
    let format = if cached.format.is_empty() {
        file.extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default()
            .to_ascii_uppercase()
    } else {
        cached.format
    };

    Some(Track {
        id: track_id(&cached.rel),
        title: cached.title,
        artist: cached.artist,
        album: cached.album,
        album_artist: cached.album_artist,
        track_no: cached.track_no,
        year: cached.year,
        genre: cached.genre,
        duration: cached.duration,
        format,
        codec: cached.codec,
        size: cached.size,
        mtime: cached.mtime,
        direct: cached.direct,
        has_cover: cached.has_cover || sidecar_cover.is_some(),
        has_lyrics,
        rel: cached.rel,
        file,
        sidecar_cover,
        embedded_lyrics: cached.embedded_lyrics,
    })
}

async fn run_ffprobe(ffprobe: &str, path: &Path) -> Result<FfprobeOutput> {
    let child = Command::new(ffprobe)
        .args([
            "-v",
            "error",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
        ])
        .arg(path)
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output();

    let output = timeout(PROBE_TIMEOUT, child)
        .await
        .context("ffprobe timed out")??;
    if !output.status.success() {
        anyhow::bail!("ffprobe exited with {}", output.status);
    }
    serde_json::from_slice(&output.stdout).context("invalid ffprobe json")
}

async fn load_cache_file(config: &Config) -> Vec<CachedTrack> {
    let Ok(data) = tokio::fs::read(config.library_cache_path()).await else {
        return Vec::new();
    };
    serde_json::from_slice::<CacheFile>(&data)
        .map(|cache| {
            if cache.version == CACHE_VERSION {
                cache.tracks
            } else {
                Vec::new()
            }
        })
        .unwrap_or_default()
}

async fn save_cache(config: &Config, tracks: &[Track], scanned_at: u64) {
    let cache = CacheFile {
        version: CACHE_VERSION,
        scanned_at,
        tracks: tracks.iter().map(CachedTrack::from).collect(),
    };
    let path = config.library_cache_path();
    let temp = path.with_extension("json.tmp");
    let result = async {
        let data = serde_json::to_vec(&cache)?;
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        tokio::fs::write(&temp, data).await?;
        tokio::fs::rename(&temp, &path).await?;
        Ok::<_, anyhow::Error>(())
    }
    .await;
    if let Err(error) = result {
        warn!(%error, "failed to save library cache");
        let _ = tokio::fs::remove_file(&temp).await;
    }
}

impl From<&Track> for CachedTrack {
    fn from(track: &Track) -> Self {
        Self {
            rel: track.rel.clone(),
            mtime: track.mtime,
            size: track.size,
            title: track.title.clone(),
            artist: track.artist.clone(),
            album: track.album.clone(),
            album_artist: track.album_artist.clone(),
            track_no: track.track_no,
            year: track.year.clone(),
            genre: track.genre.clone(),
            duration: track.duration,
            format: track.format.clone(),
            codec: track.codec.clone(),
            direct: track.direct,
            has_cover: track.has_cover,
            embedded_lyrics: track.embedded_lyrics.clone(),
        }
    }
}

pub fn track_id(rel: &str) -> String {
    URL_SAFE_NO_PAD.encode(rel.as_bytes())
}

fn fallback_title(path: &Path) -> String {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().trim().to_string())
        .unwrap_or_default();
    if stem.is_empty() {
        return "未知曲目".to_string();
    }
    // Strip common leading track numbers ("01 - Song") without mangling titles
    // such as "24K Magic".
    let digit_end = stem
        .char_indices()
        .find(|(_, c)| !c.is_ascii_digit())
        .map(|(index, _)| index)
        .unwrap_or(stem.len());
    if (1..=3).contains(&digit_end) {
        let rest = &stem[digit_end..];
        if rest.starts_with([' ', '-', '_', '.', '、']) {
            let cleaned = rest.trim_start_matches([' ', '-', '_', '.', '、']).trim();
            if !cleaned.is_empty() {
                return cleaned.to_string();
            }
        }
    }
    stem
}

fn path_fallbacks(_config: &Config, rel: &str) -> (Option<String>, Option<String>) {
    let parts: Vec<&str> = rel.split('/').collect();
    if parts.len() < 2 {
        return (None, None);
    }
    let album = Some(parts[parts.len() - 2].to_string());
    let artist = if parts.len() >= 3 {
        Some(parts[parts.len() - 3].to_string())
    } else {
        None
    };
    (artist, album)
}

fn tag<'a>(tags: Option<&'a HashMap<String, String>>, key: &str) -> Option<&'a str> {
    tags?
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(key))
        .map(|(_, v)| v.trim())
        .filter(|v| !v.is_empty())
}

fn tag_any<'a>(tags: Option<&'a HashMap<String, String>>, keys: &[&str]) -> Option<&'a str> {
    keys.iter().find_map(|key| tag(tags, key))
}

fn parse_track_no(value: &str) -> Option<u32> {
    let digits: String = value
        .trim()
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().ok().filter(|n| *n > 0)
}

fn parse_year(value: &str) -> Option<String> {
    let year: String = value
        .trim()
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .take(4)
        .collect();
    if year.len() == 4 {
        Some(year)
    } else {
        None
    }
}

pub fn is_direct_playable(ext: &str, codec: &str) -> bool {
    let codec = codec.to_ascii_lowercase();
    match ext {
        "mp3" => true,
        "m4a" | "m4b" | "mp4" => matches!(codec.as_str(), "aac" | "mp3"),
        "flac" => true,
        "wav" | "wave" => codec.is_empty() || codec.starts_with("pcm_"),
        "ogg" | "oga" | "opus" => matches!(codec.as_str(), "opus" | "vorbis"),
        "webm" | "weba" => matches!(codec.as_str(), "opus" | "vorbis"),
        _ => false,
    }
}

/// Locate a sidecar `.lrc` with the same stem as the audio file.
pub fn find_lrc(file: &Path) -> Option<PathBuf> {
    let stem = file.file_stem()?;
    let dir = file.parent()?;
    for ending in ["lrc", "LRC", "Lrc"] {
        let candidate = dir.join(stem).with_extension(ending);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// Locate common folder artwork next to a track.
pub fn find_cover_file(dir: &Path) -> Option<PathBuf> {
    for name in COVER_NAMES {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_playable_formats() {
        assert!(is_direct_playable("mp3", "mp3"));
        assert!(is_direct_playable("m4a", "aac"));
        assert!(!is_direct_playable("m4a", "alac"));
        assert!(is_direct_playable("flac", "flac"));
        assert!(is_direct_playable("wav", "pcm_s24le"));
        assert!(is_direct_playable("ogg", "vorbis"));
        assert!(!is_direct_playable("wma", "wmav2"));
        assert!(!is_direct_playable("ape", "ape"));
        assert!(!is_direct_playable("aiff", "pcm_s16be"));
    }

    #[test]
    fn track_ids_are_url_safe() {
        let id = track_id("Artist/Album/01 - Song.flac");
        assert!(!id.contains('/'));
        assert!(!id.contains('+'));
        assert!(!id.is_empty());
    }

    #[test]
    fn parses_track_and_year() {
        assert_eq!(parse_track_no("03/12"), Some(3));
        assert_eq!(parse_track_no("0"), None);
        assert_eq!(parse_year("2023-04-01"), Some("2023".into()));
        assert_eq!(parse_year("23"), None);
    }
}
