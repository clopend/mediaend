use std::{path::Path, time::UNIX_EPOCH};

use axum::{
    body::Body,
    http::{header, HeaderValue, Method, Request, Response, StatusCode},
};
use tokio::{
    fs::File,
    io::{AsyncSeekExt, SeekFrom},
};
use tokio_util::io::ReaderStream;

/// Serve a file with single-range support, conditional ETags and HEAD support.
/// Used for both original audio files and cached transcodes.
pub async fn serve_file(
    req: Request<Body>,
    path: &Path,
    content_type: &str,
    cache_control: &str,
) -> Response<Body> {
    let metadata = match tokio::fs::metadata(path).await {
        Ok(metadata) if metadata.is_file() => metadata,
        Ok(_) => return error_response(StatusCode::NOT_FOUND, "not a file"),
        Err(_) => return error_response(StatusCode::NOT_FOUND, "file not found"),
    };
    let total = metadata.len();
    let modified = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let etag = format!("\"{modified:x}-{total:x}\"");

    if let Some(value) = req
        .headers()
        .get(header::IF_NONE_MATCH)
        .and_then(|value| value.to_str().ok())
    {
        if value.split(',').any(|candidate| candidate.trim() == etag) {
            return Response::builder()
                .status(StatusCode::NOT_MODIFIED)
                .header(header::ETAG, etag)
                .header(header::CACHE_CONTROL, cache_control)
                .header(header::ACCEPT_RANGES, "bytes")
                .body(Body::empty())
                .unwrap_or_else(|_| error_response(StatusCode::INTERNAL_SERVER_ERROR, "response"));
        }
    }

    let range = req
        .headers()
        .get(header::RANGE)
        .and_then(|value| value.to_str().ok())
        .map(|value| parse_range(value, total))
        .unwrap_or(RangeRequest::Full);

    let (status, start, length, content_range) = match range {
        RangeRequest::Full => (StatusCode::OK, 0, total, None),
        RangeRequest::Partial(start, end) => (
            StatusCode::PARTIAL_CONTENT,
            start,
            end - start + 1,
            Some(format!("bytes {start}-{end}/{total}")),
        ),
        RangeRequest::Unsatisfiable => {
            return Response::builder()
                .status(StatusCode::RANGE_NOT_SATISFIABLE)
                .header(header::CONTENT_RANGE, format!("bytes */{total}"))
                .header(header::ACCEPT_RANGES, "bytes")
                .body(Body::empty())
                .unwrap_or_else(|_| error_response(StatusCode::INTERNAL_SERVER_ERROR, "response"));
        }
    };

    let mut builder = Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, content_type)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CACHE_CONTROL, cache_control)
        .header(header::ETAG, etag)
        .header(header::CONTENT_LENGTH, length.to_string());
    if let Some(value) = content_range {
        builder = builder.header(header::CONTENT_RANGE, value);
    }

    if req.method() == Method::HEAD {
        return builder
            .body(Body::empty())
            .unwrap_or_else(|_| error_response(StatusCode::INTERNAL_SERVER_ERROR, "response"));
    }

    let mut file = match File::open(path).await {
        Ok(file) => file,
        Err(_) => return error_response(StatusCode::NOT_FOUND, "file not found"),
    };
    if start > 0 && file.seek(SeekFrom::Start(start)).await.is_err() {
        return error_response(StatusCode::INTERNAL_SERVER_ERROR, "seek failed");
    }
    let stream = ReaderStream::new(file.take(length));
    builder
        .body(Body::from_stream(stream))
        .unwrap_or_else(|_| error_response(StatusCode::INTERNAL_SERVER_ERROR, "response"))
}

use tokio::io::AsyncReadExt;

enum RangeRequest {
    Full,
    Partial(u64, u64),
    Unsatisfiable,
}

/// Parse `bytes=...`. Multiple ranges are answered with the full file, which is
/// legal and keeps the implementation small.
fn parse_range(value: &str, total: u64) -> RangeRequest {
    let Some(spec) = value.trim().strip_prefix("bytes=") else {
        return RangeRequest::Full;
    };
    if spec.contains(',') {
        return RangeRequest::Full;
    }
    let Some((start, end)) = spec.split_once('-') else {
        return RangeRequest::Full;
    };
    let start = start.trim();
    let end = end.trim();

    if start.is_empty() {
        let Ok(suffix) = end.parse::<u64>() else {
            return RangeRequest::Full;
        };
        if suffix == 0 || total == 0 {
            return RangeRequest::Unsatisfiable;
        }
        let length = suffix.min(total);
        return RangeRequest::Partial(total - length, total - 1);
    }

    let Ok(start) = start.parse::<u64>() else {
        return RangeRequest::Full;
    };
    if start >= total {
        return RangeRequest::Unsatisfiable;
    }
    let end = if end.is_empty() {
        total - 1
    } else {
        match end.parse::<u64>() {
            Ok(end) => end.min(total - 1),
            Err(_) => return RangeRequest::Full,
        }
    };
    if end < start {
        return RangeRequest::Unsatisfiable;
    }
    RangeRequest::Partial(start, end)
}

pub fn content_type_for(path: &Path) -> &'static str {
    mime_guess::from_path(path)
        .first_raw()
        .unwrap_or("application/octet-stream")
}

fn error_response(status: StatusCode, message: &'static str) -> Response<Body> {
    let mut response = Response::new(Body::from(message));
    *response.status_mut() = status;
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ranges() {
        match parse_range("bytes=0-99", 1000) {
            RangeRequest::Partial(0, 99) => {}
            _ => panic!("expected 0-99"),
        }
        match parse_range("bytes=900-", 1000) {
            RangeRequest::Partial(900, 999) => {}
            _ => panic!("expected 900-999"),
        }
        match parse_range("bytes=-100", 1000) {
            RangeRequest::Partial(900, 999) => {}
            _ => panic!("expected suffix range"),
        }
        assert!(matches!(
            parse_range("bytes=1000-", 1000),
            RangeRequest::Unsatisfiable
        ));
        assert!(matches!(
            parse_range("bytes=0-10,20-30", 1000),
            RangeRequest::Full
        ));
    }
}
