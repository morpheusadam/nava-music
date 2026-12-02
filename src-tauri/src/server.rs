//! Token-protected loopback HTTP server (127.0.0.1:<random>): audio with Range
//! support (served while the cache file grows) and an image proxy with disk cache.
use std::io::SeekFrom;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{anyhow, Result};
use axum::body::{Body, Bytes};
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncSeekExt};

use crate::paths;
use crate::state::AppState;

#[derive(Deserialize)]
struct TokenQuery {
    t: Option<String>,
    u: Option<String>,
}

pub async fn serve(listener: std::net::TcpListener, state: Arc<AppState>) {
    let app = Router::new()
        .route("/audio/:id", get(audio))
        .route("/img", get(img))
        .route("/local/:hex", get(local_audio))
        .route("/localart/:hex", get(local_art))
        .route("/srv/:sid/:song", get(srv_audio))
        .route("/srvart/:sid/:cover", get(srv_art))
        .route("/radio/:uuid", get(radio_stream))
        .route("/radioart", get(radio_art))
        .route("/mcp", axum::routing::post(crate::ai::mcp::http_post).get(crate::ai::mcp::http_get))
        .with_state(state);
    let listener = match tokio::net::TcpListener::from_std(listener) {
        Ok(l) => l,
        Err(e) => {
            tracing::error!("loopback server could not start: {e}");
            return;
        }
    };
    if let Err(e) = axum::serve(listener, app).await {
        tracing::error!("loopback server stopped: {e}");
    }
}

fn plain(status: StatusCode, msg: &str) -> Response {
    (status, [(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")], msg.to_string()).into_response()
}

fn valid_video_id(id: &str) -> bool {
    id.len() == 11 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Parses `bytes=start-end` (single range only).
pub fn parse_range(h: Option<&HeaderValue>, total: u64) -> Option<(u64, u64)> {
    let s = h?.to_str().ok()?.strip_prefix("bytes=")?;
    let (a, b) = s.split(',').next()?.split_once('-')?;
    if total == 0 {
        return None;
    }
    if a.is_empty() {
        let n: u64 = b.parse().ok()?;
        return Some((total.saturating_sub(n), total - 1));
    }
    let start: u64 = a.parse().ok()?;
    let end: u64 = if b.is_empty() { total - 1 } else { b.parse::<u64>().ok()?.min(total - 1) };
    if start > end {
        return None;
    }
    Some((start, end))
}

fn partial_headers(resp: &mut Response, mime: &str, start: u64, end: u64, total: u64, ranged: bool) {
    let h = resp.headers_mut();
    if let Ok(v) = HeaderValue::from_str(mime) {
        h.insert(header::CONTENT_TYPE, v);
    }
    h.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    h.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, HeaderValue::from_static("*"));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if let Ok(v) = HeaderValue::from_str(&(end - start + 1).to_string()) {
        h.insert(header::CONTENT_LENGTH, v);
    }
    if ranged {
        if let Ok(v) = HeaderValue::from_str(&format!("bytes {start}-{end}/{total}")) {
            h.insert(header::CONTENT_RANGE, v);
        }
        *resp.status_mut() = StatusCode::PARTIAL_CONTENT;
    }
}

async fn audio(State(st): State<Arc<AppState>>, Path(id): Path<String>, Query(q): Query<TokenQuery>, headers: HeaderMap) -> Response {
    if q.t.as_deref() != Some(st.token.as_str()) {
        return plain(StatusCode::FORBIDDEN, "forbidden");
    }
    if !valid_video_id(&id) {
        return plain(StatusCode::BAD_REQUEST, "bad id");
    }
    let range_h = headers.get(header::RANGE);

    // 1) Fully cached: straight from disk, zero network.
    if let Some(c) = st.cache.cached(&id) {
        let (start, end) = parse_range(range_h, c.size).unwrap_or((0, c.size.saturating_sub(1)));
        let mut f = match tokio::fs::File::open(&c.path).await {
            Ok(f) => f,
            Err(_) => return plain(StatusCode::NOT_FOUND, "missing"),
        };
        if f.seek(SeekFrom::Start(start)).await.is_err() {
            return plain(StatusCode::INTERNAL_SERVER_ERROR, "seek");
        }
        let len = end - start + 1;
        st.cache.note_served_from_cache(len);
        let stream = tokio_util_stream(f.take(len));
        let mut resp = Response::new(Body::from_stream(stream));
        partial_headers(&mut resp, &c.mime, start, end, c.size, range_h.is_some());
        return resp;
    }

    // 2) Not cached: start/attach to the background download and stream the growing file.
    let t = st.cache.ensure_transfer(&id);
    let mut rx = t.tx.subscribe();
    let total = loop {
        let p = rx.borrow().clone();
        if let Some(e) = p.error {
            return plain(StatusCode::BAD_GATEWAY, &e);
        }
        if p.total > 0 {
            break p.total;
        }
        match tokio::time::timeout(Duration::from_secs(90), rx.changed()).await {
            Ok(Ok(())) => {}
            _ => return plain(StatusCode::GATEWAY_TIMEOUT, "stream did not start"),
        }
    };
    let (start, end) = parse_range(range_h, total).unwrap_or((0, total - 1));
    let mime = t.mime.read().clone();
    let path = t.path.clone();
    let state = GrowState { path, file: None, pos: start, end, rx, _t: t };
    let stream = futures_util::stream::unfold(state, |mut s| async move {
        if s.pos > s.end {
            return None;
        }
        loop {
            let p = s.rx.borrow().clone();
            if p.error.is_some() {
                return None;
            }
            if p.written > s.pos {
                break;
            }
            if p.done {
                return None;
            }
            if s.rx.changed().await.is_err() {
                return None;
            }
        }
        let avail = s.rx.borrow().written;
        let want = (avail.min(s.end + 1) - s.pos).min(256 * 1024) as usize;
        if s.file.is_none() {
            s.file = tokio::fs::File::open(&s.path).await.ok();
        }
        let f = s.file.as_mut()?;
        if f.seek(SeekFrom::Start(s.pos)).await.is_err() {
            return None;
        }
        let mut buf = vec![0u8; want];
        match f.read_exact(&mut buf).await {
            Ok(_) => {
                s.pos += want as u64;
                Some((Ok::<Bytes, std::io::Error>(Bytes::from(buf)), s))
            }
            Err(e) => Some((Err(e), s)),
        }
    });
    let mut resp = Response::new(Body::from_stream(stream));
    partial_headers(&mut resp, &mime, start, end, total, range_h.is_some());
    resp
}

struct GrowState {
    path: PathBuf,
    file: Option<tokio::fs::File>,
    pos: u64,
    end: u64,
    rx: tokio::sync::watch::Receiver<crate::cache::Progress>,
    _t: Arc<crate::cache::Transfer>,
}

fn valid_hex(h: &str) -> bool {
    h.len() == 16 && h.chars().all(|c| c.is_ascii_hexdigit())
}

/// Local library files (only scanned paths, looked up by id), with Range support.
async fn local_audio(State(st): State<Arc<AppState>>, Path(hex): Path<String>, Query(q): Query<TokenQuery>, headers: HeaderMap) -> Response {
    if q.t.as_deref() != Some(st.token.as_str()) {
        return plain(StatusCode::FORBIDDEN, "forbidden");
    }
    if !valid_hex(&hex) {
        return plain(StatusCode::BAD_REQUEST, "bad id");
    }
    let Some(path) = st.library.path(&hex) else { return plain(StatusCode::NOT_FOUND, "unknown") };
    let mut f = match tokio::fs::File::open(&path).await {
        Ok(f) => f,
        Err(_) => return plain(StatusCode::NOT_FOUND, "file missing"),
    };
    let size = f.metadata().await.map(|m| m.len()).unwrap_or(0);
    if size == 0 {
        return plain(StatusCode::NOT_FOUND, "empty");
    }
    let range_h = headers.get(header::RANGE);
    let (start, end) = parse_range(range_h, size).unwrap_or((0, size - 1));
    if f.seek(SeekFrom::Start(start)).await.is_err() {
        return plain(StatusCode::INTERNAL_SERVER_ERROR, "seek");
    }
    let mut resp = Response::new(Body::from_stream(tokio_util_stream(f.take(end - start + 1))));
    partial_headers(&mut resp, crate::library::mime_for(&path), start, end, size, range_h.is_some());
    resp
}

async fn local_art(State(st): State<Arc<AppState>>, Path(hex): Path<String>, Query(q): Query<TokenQuery>) -> Response {
    if q.t.as_deref() != Some(st.token.as_str()) {
        return plain(StatusCode::FORBIDDEN, "forbidden");
    }
    if !valid_hex(&hex) {
        return plain(StatusCode::BAD_REQUEST, "bad id");
    }
    let lib = st.library.clone();
    match tokio::task::spawn_blocking(move || lib.art(&hex)).await.ok().flatten() {
        Some((b, mime)) => (
            StatusCode::OK,
            [(header::CONTENT_TYPE, mime), (header::CACHE_CONTROL, "public, max-age=86400".into()), (header::ACCESS_CONTROL_ALLOW_ORIGIN, "*".into())],
            b,
        )
            .into_response(),
        None => plain(StatusCode::NOT_FOUND, "no art"),
    }
}

/// Personal-server audio (Subsonic stream.view), proxied directly (no proxy lanes) with Range passthrough.
async fn srv_audio(State(st): State<Arc<AppState>>, Path((sid, song)): Path<(String, String)>, Query(q): Query<TokenQuery>, headers: HeaderMap) -> Response {
    if q.t.as_deref() != Some(st.token.as_str()) {
        return plain(StatusCode::FORBIDDEN, "forbidden");
    }
    if !crate::subsonic::safe_id(&song) {
        return plain(StatusCode::BAD_REQUEST, "bad id");
    }
    let Some(cfg) = crate::subsonic::find(&st, &sid) else { return plain(StatusCode::NOT_FOUND, "server removed") };
    let url = match crate::subsonic::stream_url(&cfg, &song) {
        Ok(u) => u,
        Err(e) => return plain(StatusCode::UNAUTHORIZED, &e.to_string()),
    };
    let mut req = crate::subsonic::client_direct().get(url);
    if let Some(r) = headers.get(header::RANGE) {
        req = req.header(header::RANGE, r.clone());
    }
    let up = match req.send().await {
        Ok(r) => r,
        Err(e) => return plain(StatusCode::BAD_GATEWAY, &format!("server unreachable: {}", e.without_url())),
    };
    let status = up.status();
    let ctype = up.headers().get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("audio/mpeg").to_string();
    if ctype.contains("json") || ctype.contains("xml") {
        return plain(StatusCode::BAD_GATEWAY, "server refused the stream");
    }
    let mut b = Response::builder()
        .status(StatusCode::from_u16(status.as_u16()).unwrap_or(StatusCode::OK))
        .header(header::CONTENT_TYPE, ctype)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*");
    for h in [header::CONTENT_LENGTH, header::CONTENT_RANGE] {
        if let Some(v) = up.headers().get(&h) {
            b = b.header(h, v.clone());
        }
    }
    b.body(Body::from_stream(up.bytes_stream())).unwrap_or_else(|_| plain(StatusCode::INTERNAL_SERVER_ERROR, "stream"))
}

async fn srv_art(State(st): State<Arc<AppState>>, Path((sid, cover)): Path<(String, String)>, Query(q): Query<TokenQuery>) -> Response {
    if q.t.as_deref() != Some(st.token.as_str()) {
        return plain(StatusCode::FORBIDDEN, "forbidden");
    }
    let Some(cfg) = crate::subsonic::find(&st, &sid) else { return plain(StatusCode::NOT_FOUND, "server removed") };
    match crate::subsonic::cover_file(&cfg, &cover).await {
        Ok(p) => match tokio::fs::read(&p).await {
            Ok(b) => (
                StatusCode::OK,
                [(header::CONTENT_TYPE, sniff_mime(&b)), (header::CACHE_CONTROL, "public, max-age=604800"), (header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")],
                b,
            )
                .into_response(),
            Err(_) => plain(StatusCode::NOT_FOUND, "missing"),
        },
        Err(_) => plain(StatusCode::NOT_FOUND, "no art"),
    }
}

fn tokio_util_stream<R: tokio::io::AsyncRead + Unpin + Send + 'static>(r: R) -> impl futures_util::Stream<Item = std::io::Result<Bytes>> {
    futures_util::stream::unfold(r, |mut r| async move {
        let mut buf = vec![0u8; 128 * 1024];
        match r.read(&mut buf).await {
            Ok(0) => None,
            Ok(n) => {
                buf.truncate(n);
                Some((Ok(Bytes::from(buf)), r))
            }
            Err(e) => Some((Err(e), r)),
        }
    })
}

fn allowed_image_host(url: &url::Url) -> bool {
    let Some(h) = url.host_str() else { return false };
    url.scheme() == "https"
        && (["ytimg.com", "ggpht.com", "googleusercontent.com", "gstatic.com"].iter().any(|d| h == *d || h.ends_with(&format!(".{d}")))
            // Generated cover art of "Mixed for you" tiles.
            || (h == "music.youtube.com" && url.path() == "/image/mixart"))
}

pub fn sniff_mime(b: &[u8]) -> &'static str {
    if b.starts_with(&[0xFF, 0xD8]) {
        "image/jpeg"
    } else if b.starts_with(&[0x89, b'P', b'N', b'G']) {
        "image/png"
    } else if b.len() > 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        "image/webp"
    } else {
        "application/octet-stream"
    }
}

/// Downloads (or reads from disk cache) an image through the active proxy.
pub async fn fetch_image(st: &AppState, raw: &str) -> Result<PathBuf> {
    let url = url::Url::parse(raw)?;
    if !allowed_image_host(&url) {
        return Err(anyhow!("host not allowed"));
    }
    let name = hex::encode(Sha256::digest(raw.as_bytes()));
    let path = paths::image_cache_dir().join(name);
    if path.exists() {
        return Ok(path);
    }
    let r = st.net.send(|c| c.get(url.as_str()).timeout(Duration::from_secs(20))).await?;
    if !r.status().is_success() {
        return Err(anyhow!("image HTTP {}", r.status()));
    }
    let bytes = r.bytes().await?;
    let tmp = path.with_extension("tmp");
    tokio::fs::write(&tmp, &bytes).await?;
    tokio::fs::rename(&tmp, &path).await?;
    Ok(path)
}

async fn img(State(st): State<Arc<AppState>>, Query(q): Query<TokenQuery>) -> Response {
    if q.t.as_deref() != Some(st.token.as_str()) {
        return plain(StatusCode::FORBIDDEN, "forbidden");
    }
    let Some(u) = q.u else { return plain(StatusCode::BAD_REQUEST, "missing u") };
    match fetch_image(&st, &u).await {
        Ok(p) => match tokio::fs::read(&p).await {
            Ok(b) => {
                let mime = sniff_mime(&b);
                (
                    StatusCode::OK,
                    [
                        (header::CONTENT_TYPE, mime),
                        (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
                        (header::ACCESS_CONTROL_ALLOW_ORIGIN, "*"),
                    ],
                    b,
                )
                    .into_response()
            }
            Err(_) => plain(StatusCode::NOT_FOUND, "missing"),
        },
        Err(e) => {
            tracing::debug!("image failed: {e}");
            plain(StatusCode::BAD_GATEWAY, "image unavailable")
        }
    }
}

/// Live internet-radio stream relay (CORS headers for the Web Audio graph).
async fn radio_stream(State(st): State<Arc<AppState>>, Path(uuid): Path<String>, Query(q): Query<TokenQuery>) -> Response {
    if q.t.as_deref() != Some(st.token.as_str()) {
        return plain(StatusCode::FORBIDDEN, "forbidden");
    }
    if uuid.len() > 64 || !uuid.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return plain(StatusCode::BAD_REQUEST, "bad id");
    }
    crate::radio::serve_stream(st, uuid).await
}

/// Radio station logos (any http/https host, size-capped, disk cached).
async fn radio_art(State(st): State<Arc<AppState>>, Query(q): Query<TokenQuery>) -> Response {
    if q.t.as_deref() != Some(st.token.as_str()) {
        return plain(StatusCode::FORBIDDEN, "forbidden");
    }
    let Some(u) = q.u else { return plain(StatusCode::BAD_REQUEST, "missing u") };
    match crate::radio::fetch_art(&st, &u).await {
        Ok((mime, b)) => (
            StatusCode::OK,
            [
                (header::CONTENT_TYPE, mime),
                (header::CACHE_CONTROL, "public, max-age=2592000".to_string()),
                (header::ACCESS_CONTROL_ALLOW_ORIGIN, "*".to_string()),
            ],
            b,
        )
            .into_response(),
        Err(e) => {
            tracing::debug!("radio art failed: {e}");
            plain(StatusCode::BAD_GATEWAY, "logo unavailable")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges() {
        let h = |s: &str| HeaderValue::from_str(s).unwrap();
        assert_eq!(parse_range(Some(&h("bytes=0-")), 100), Some((0, 99)));
        assert_eq!(parse_range(Some(&h("bytes=10-19")), 100), Some((10, 19)));
        assert_eq!(parse_range(Some(&h("bytes=-10")), 100), Some((90, 99)));
        assert_eq!(parse_range(Some(&h("bytes=50-500")), 100), Some((50, 99)));
        assert_eq!(parse_range(Some(&h("bytes=80-10")), 100), None);
        assert_eq!(parse_range(None, 100), None);
    }

    #[test]
    fn hosts() {
        assert!(allowed_image_host(&url::Url::parse("https://i.ytimg.com/a.jpg").unwrap()));
        assert!(allowed_image_host(&url::Url::parse("https://lh3.googleusercontent.com/x").unwrap()));
        assert!(!allowed_image_host(&url::Url::parse("https://evil.com/x").unwrap()));
        assert!(!allowed_image_host(&url::Url::parse("http://i.ytimg.com/a.jpg").unwrap()));
        assert!(allowed_image_host(&url::Url::parse("https://music.youtube.com/image/mixart?r=abc").unwrap()));
        assert!(!allowed_image_host(&url::Url::parse("https://music.youtube.com/watch?v=x").unwrap()));
    }
}
