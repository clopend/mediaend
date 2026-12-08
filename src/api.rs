use std::sync::Arc;

use axum::{
    body::Body,
    extract::{Path, Query, Request, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tracing::warn;

use crate::{
    http,
    library::{find_lrc, LibraryStats, Track},
    lyrics::{parse_lrc, Lyrics},
    state::SharedState,
};

const MAX_LYRICS_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryResponse {
    scanned_at: u64,
    scanning: bool,
    tracks: Vec<Arc<Track>>,
    stats: LibraryStats,
}

pub async fn health() -> Json<Value> {
    Json(json!({
        "status": "ok",
        "version": env!("CARGO_PKG_VERSION"),
    }))
}

pub async fn status(State(state): State<SharedState>) -> Json<Value> {
    let library = state.library.read().await;
    Json(json!({
        "scanning": state.is_scanning(),
        "tracks": library.stats.tracks,
        "scannedAt": library.scanned_at,
        "uptimeSeconds": crate::state::now_secs().saturating_sub(state.started_at),
        "version": env!("CARGO_PKG_VERSION"),
    }))
}

pub async fn library(State(state): State<SharedState>) -> Json<LibraryResponse> {
    let (scanned_at, scanning, tracks, stats) = {
        let library = state.library.read().await;
        (
            library.scanned_at,
            state.is_scanning(),
            library.tracks.clone(),
            library.stats.clone(),
        )
    };
    Json(LibraryResponse {
        scanned_at,
        scanning,
        tracks,
        stats,
    })
}

pub async fn scan(State(state): State<SharedState>) -> Response {
    if state.trigger_scan() {
        (StatusCode::ACCEPTED, Json(json!({ "status": "started" }))).into_response()
    } else {
        (
            StatusCode::OK,
            Json(json!({ "status": "already_scanning" })),
        )
            .into_response()
    }
}

#[derive(Debug, Default, Deserialize)]
pub struct StreamQuery {
    #[serde(default)]
    force: Option<String>,
}

pub async fn stream(
    State(state): State<SharedState>,
    Path(id): Path<String>,
    Query(query): Query<StreamQuery>,
    request: Request<Body>,
) -> Response {
    let Some(track) = state.library.read().await.get(&id) else {
        return api_error(StatusCode::NOT_FOUND, "track not found");
    };

    let force = query
        .force
        .as_deref()
        .is_some_and(|value| matches!(value, "1" | "true" | "transcode"));
    let transcoded = force || !track.direct;

    let (path, cache_control) = if transcoded {
        match state.media.get_transcoded(&track).await {
            Ok(path) => (path, "public, max-age=31536000, immutable"),
            Err(error) => {
                warn!(track = %track.rel, %error, "transcode request failed");
                return api_error(StatusCode::BAD_GATEWAY, format!("无法转码该音频：{error}"));
            }
        }
    } else {
        (track.file.clone(), "public, max-age=3600")
    };

    let content_type = http::content_type_for(&path);
    http::serve_file(request, &path, content_type, cache_control).await
}

pub async fn cover(
    State(state): State<SharedState>,
    Path(id): Path<String>,
    request: Request<Body>,
) -> Response {
    let Some(track) = state.library.read().await.get(&id) else {
        return api_error(StatusCode::NOT_FOUND, "track not found");
    };
    match state.media.get_cover(&track).await {
        Ok(Some(path)) => {
            let content_type = http::content_type_for(&path);
            http::serve_file(
                request,
                &path,
                content_type,
                "public, max-age=31536000, immutable",
            )
            .await
        }
        Ok(None) => api_error(StatusCode::NOT_FOUND, "no cover art"),
        Err(error) => {
            warn!(track = %track.rel, %error, "cover request failed");
            api_error(StatusCode::INTERNAL_SERVER_ERROR, "cover extraction failed")
        }
    }
}

pub async fn lyrics(State(state): State<SharedState>, Path(id): Path<String>) -> Response {
    let Some(track) = state.library.read().await.get(&id) else {
        return api_error(StatusCode::NOT_FOUND, "track not found");
    };

    let mut raw: Option<Vec<u8>> = None;
    if let Some(path) = find_lrc(&track.file) {
        match tokio::fs::metadata(&path).await {
            Ok(metadata) if metadata.len() <= MAX_LYRICS_BYTES => {
                raw = tokio::fs::read(&path).await.ok();
            }
            Ok(_) => warn!(path = %path.display(), "lyrics file too large; ignoring"),
            Err(_) => {}
        }
    }
    if raw.is_none() {
        if let Some(embedded) = &track.embedded_lyrics {
            raw = Some(embedded.as_bytes().to_vec());
        }
    }

    let parsed: Lyrics = raw
        .map(decode_text)
        .map(|text| parse_lrc(&text))
        .unwrap_or_default();
    Json(parsed).into_response()
}

pub async fn api_not_found() -> Response {
    api_error(StatusCode::NOT_FOUND, "unknown API endpoint")
}

fn api_error(status: StatusCode, message: impl Into<String>) -> Response {
    let message = message.into();
    let mut response = (status, Json(json!({ "error": message }))).into_response();
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
    response
}

/// Decode LRC files that are UTF-8, UTF-16 or GB18030 (common for Chinese
/// lyric files). Unknown encodings fall back to lossy UTF-8.
fn decode_text(bytes: Vec<u8>) -> String {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(&bytes[3..]).into_owned();
    }
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let (text, _, _) = encoding_rs::UTF_16LE.decode(&bytes[2..]);
        return text.into_owned();
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        let (text, _, _) = encoding_rs::UTF_16BE.decode(&bytes[2..]);
        return text.into_owned();
    }
    match String::from_utf8(bytes) {
        Ok(text) => text,
        Err(error) => {
            let bytes = error.into_bytes();
            let (text, _, _) = encoding_rs::GB18030.decode(&bytes);
            text.into_owned()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_gb18030_lyrics() {
        let (bytes, _, _) = encoding_rs::GB18030.encode("你好");
        assert_eq!(decode_text(bytes.into_owned()), "你好");
    }

    #[test]
    fn decodes_utf16_lyrics() {
        let text = "hello";
        let mut bytes = vec![0xFF, 0xFE];
        for unit in text.encode_utf16() {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        assert_eq!(decode_text(bytes), text);
    }
}
