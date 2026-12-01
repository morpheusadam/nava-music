//! Radio: YouTube Music radios (artist radio, moods & genres) and live internet radio
//! through the community Radio Browser API (https://www.radio-browser.info, data is public/CC0).
//!
//! Live streams play through the loopback server (`/radio/<uuid>`) so the player's audio element
//! gets CORS headers and Extra Sound / FX / the visualizer keep working. ICY "now playing" titles
//! are stripped from the stream and kept for `radio_now`.
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use anyhow::{anyhow, Result};
use axum::body::{Body, Bytes};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use futures_util::StreamExt;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tauri::State;

use crate::innertube::{at, collect_sections, find_all, find_first, text, Item, Section};
use crate::paths;
use crate::state::AppState;

/// Prefix of live-station track ids (`radio:<stationuuid>`).
pub const PREFIX: &str = "radio:";
const UA: &str = "Nava/0.2";
const MIRRORS: [&str; 3] = ["de1", "nl1", "at1"];
const DAY: u64 = 24 * 3600;

type S<'a> = State<'a, Arc<AppState>>;

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

// ---------------------------------------------------------------- stations

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Station {
    pub uuid: String,
    pub name: String,
    /// Stream URL (url_resolved when known).
    pub url: String,
    pub homepage: String,
    pub favicon: String,
    pub tags: String,
    pub country: String,
    pub countrycode: String,
    pub language: String,
    pub votes: i64,
    pub clickcount: i64,
    pub codec: String,
    pub bitrate: i64,
    pub hls: bool,
}

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").trim().to_string()
}

fn n(v: &Value, k: &str) -> i64 {
    v.get(k).and_then(Value::as_i64).unwrap_or(0)
}

fn http_url(u: &str) -> bool {
    u.starts_with("http://") || u.starts_with("https://")
}

fn station_from(v: &Value) -> Option<Station> {
    let uuid = s(v, "stationuuid");
    let mut url = s(v, "url_resolved");
    if url.is_empty() {
        url = s(v, "url");
    }
    let name = s(v, "name");
    if uuid.is_empty() || name.is_empty() || !http_url(&url) {
        return None;
    }
    let hls = n(v, "hls") == 1 || url.split('?').next().unwrap_or("").to_lowercase().ends_with(".m3u8");
    let favicon = s(v, "favicon");
    Some(Station {
        uuid,
        name,
        url,
        homepage: s(v, "homepage"),
        favicon: if http_url(&favicon) { favicon } else { String::new() },
        tags: s(v, "tags"),
        country: s(v, "country"),
        countrycode: s(v, "countrycode"),
        language: s(v, "language"),
        votes: n(v, "votes"),
        clickcount: n(v, "clickcount"),
        codec: s(v, "codec"),
        bitrate: n(v, "bitrate"),
        hls,
    })
}

/// Parses a station list: drops HLS and broken rows, dedupes by name, keeps at most `limit`.
fn clean_list(v: &Value, limit: usize) -> Vec<Station> {
    let mut seen = std::collections::HashSet::new();
    v.as_array()
        .map(|a| a.as_slice())
        .unwrap_or(&[])
        .iter()
        .filter(|r| n(r, "lastcheckok") != 0)
        .filter_map(station_from)
        .filter(|st| !st.hls)
        .filter(|st| seen.insert(st.name.to_lowercase()))
        .take(limit)
        .collect()
}

// uuid -> station, fed by every list we return so `radio:<uuid>` can be resolved when played.
fn registry() -> &'static Mutex<HashMap<String, Station>> {
    static R: OnceLock<Mutex<HashMap<String, Station>>> = OnceLock::new();
    R.get_or_init(|| Mutex::new(HashMap::new()))
}

fn register(list: &[Station]) {
    let mut r = registry().lock();
    if r.len() > 4000 {
        r.clear();
    }
    for st in list {
        r.insert(st.uuid.clone(), st.clone());
    }
}

// ---------------------------------------------------------------- favourites

fn fav_file() -> std::path::PathBuf {
    paths::roaming_root().join("radio_favorites.json")
}

static FAV_LOCK: Mutex<()> = Mutex::new(());

fn read_favs() -> Vec<Station> {
    std::fs::read(fav_file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

#[tauri::command]
pub fn radio_favorites() -> Vec<Station> {
    let _g = FAV_LOCK.lock();
    let l = read_favs();
    register(&l);
    l
}

#[tauri::command]
pub fn radio_favorite_set(station: Station, on: bool) -> Result<Vec<Station>, String> {
    if station.uuid.is_empty() || !http_url(&station.url) {
        return Err("bad station".into());
    }
    let _g = FAV_LOCK.lock();
    let mut l = read_favs();
    l.retain(|x| x.uuid != station.uuid);
    if on {
        register(std::slice::from_ref(&station));
        l.insert(0, station);
    }
    let tmp = fav_file().with_extension("tmp");
    let bytes = serde_json::to_vec_pretty(&l).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, bytes).and_then(|_| std::fs::rename(&tmp, fav_file())).map_err(|e| e.to_string())?;
    Ok(l)
}

/// Favourite toggle for a station that is only known by id (the player's heart button).
#[tauri::command]
pub async fn radio_favorite_id(st: S<'_>, uuid: String, on: bool) -> Result<Vec<Station>, String> {
    let station = resolve(&st, &uuid).await.ok_or("unknown station")?;
    radio_favorite_set(station, on)
}

// ---------------------------------------------------------------- Radio Browser API

fn direct() -> &'static reqwest::Client {
    static C: OnceLock<reqwest::Client> = OnceLock::new();
    C.get_or_init(|| {
        reqwest::Client::builder().no_proxy().user_agent(UA).connect_timeout(Duration::from_secs(5)).build().unwrap_or_default()
    })
}

/// (mirror index, via proxy) that worked last; tried first next time.
static LAST: Mutex<Option<(usize, bool)>> = Mutex::new(None);

/// GET `/json/<path>` on the first reachable mirror: direct first, the proxy lane only when direct fails.
async fn api_get(st: &AppState, path: &str) -> Result<Value> {
    let mut order: Vec<(usize, bool)> = vec![];
    if let Some(l) = *LAST.lock() {
        order.push(l);
    }
    for m in 0..MIRRORS.len() {
        for proxy in [false, true] {
            if !order.contains(&(m, proxy)) {
                order.push((m, proxy));
            }
        }
    }
    let mut direct_blocked = false;
    let mut last = anyhow!("Radio Browser is unreachable");
    for (m, proxy) in order {
        if !proxy && direct_blocked {
            continue;
        }
        let url = format!("https://{}.api.radio-browser.info/json/{}", MIRRORS[m], path);
        let client = if proxy { st.net.client() } else { direct().clone() };
        let limit = Duration::from_secs(if proxy { 14 } else { 6 });
        let fut = async {
            let r = client.get(&url).header(header::USER_AGENT, UA).send().await?.error_for_status()?;
            r.json::<Value>().await
        };
        match tokio::time::timeout(limit, fut).await {
            Ok(Ok(v)) => {
                *LAST.lock() = Some((m, proxy));
                return Ok(v);
            }
            Ok(Err(e)) => {
                if !proxy && (e.is_connect() || e.is_timeout()) {
                    direct_blocked = true;
                }
                last = e.into();
            }
            Err(_) => {
                if !proxy {
                    direct_blocked = true;
                }
                last = anyhow!("timeout");
            }
        }
    }
    Err(last)
}

fn cache_path(key: &str) -> std::path::PathBuf {
    let dir = paths::local_root().join("cache").join("radio");
    let _ = std::fs::create_dir_all(&dir);
    let safe: String = key.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).collect();
    dir.join(format!("{safe}.json"))
}

#[derive(Serialize, Deserialize)]
struct Cached<T> {
    at: u64,
    data: T,
}

fn read_cache<T: serde::de::DeserializeOwned>(key: &str) -> Option<Cached<T>> {
    serde_json::from_slice(&std::fs::read(cache_path(key)).ok()?).ok()
}

fn write_cache<T: Serialize>(key: &str, data: &T) {
    if let Ok(b) = serde_json::to_vec(&Cached { at: now(), data }) {
        let _ = std::fs::write(cache_path(key), b);
    }
}

const COMMON: &str = "hidebroken=true&order=clickcount&reverse=true";

fn featured_paths(kind: &str) -> Option<Vec<String>> {
    let tag = |t: &str| vec![format!("stations/search?tag={t}&tagExact=true&order=votes&reverse=true&hidebroken=true&limit=120")];
    Some(match kind {
        "persian" => vec![
            format!("stations/search?countrycode=IR&{COMMON}&limit=120"),
            format!("stations/search?language=persian&{COMMON}&limit=80"),
            format!("stations/search?language=farsi&{COMMON}&limit=80"),
        ],
        "top_click" => vec!["stations/topclick/120?hidebroken=true".into()],
        "top_vote" => vec!["stations/topvote/120?hidebroken=true".into()],
        "lofi" => tag("lofi"),
        "jazz" => tag("jazz"),
        "classical" => tag("classical"),
        "news" => tag("news"),
        _ => return None,
    })
}

/// Featured station lists (persian, top_click, top_vote, lofi, jazz, classical, news); cached 24 h.
#[tauri::command]
pub async fn radio_featured(st: S<'_>, kind: String, force: Option<bool>) -> Result<Vec<Station>, String> {
    let queries = featured_paths(&kind).ok_or("unknown list")?;
    let key = format!("featured-{kind}");
    let old: Option<Cached<Vec<Station>>> = read_cache(&key);
    if let Some(o) = &old {
        if !force.unwrap_or(false) && now().saturating_sub(o.at) < DAY && !o.data.is_empty() {
            register(&o.data);
            return Ok(o.data.clone());
        }
    }
    let mut all: Vec<Station> = vec![];
    let mut err = None;
    for q in &queries {
        match api_get(&st, q).await {
            Ok(v) => all.extend(clean_list(&v, 200)),
            Err(e) => err = Some(e.to_string()),
        }
    }
    if all.is_empty() {
        if let Some(o) = old {
            register(&o.data);
            return Ok(o.data);
        }
        return Err(err.unwrap_or_else(|| "No stations found".into()));
    }
    if queries.len() > 1 {
        let mut seen = std::collections::HashSet::new();
        all.retain(|x| seen.insert(x.uuid.clone()));
        all.sort_by_key(|x| std::cmp::Reverse(x.clickcount));
    }
    all.truncate(80);
    write_cache(&key, &all);
    register(&all);
    Ok(all)
}

#[tauri::command]
pub async fn radio_search(st: S<'_>, query: Option<String>, country: Option<String>, language: Option<String>, tag: Option<String>) -> Result<Vec<Station>, String> {
    let mut q = vec![];
    let clean = |o: &Option<String>| o.as_deref().map(str::trim).filter(|x| !x.is_empty() && x.len() < 80).map(String::from);
    if let Some(x) = clean(&query) {
        q.push(format!("name={}", urlencoding::encode(&x)));
    }
    if let Some(x) = clean(&country) {
        if x.len() == 2 {
            q.push(format!("countrycode={}", urlencoding::encode(&x.to_uppercase())));
        } else {
            q.push(format!("country={}", urlencoding::encode(&x)));
        }
    }
    if let Some(x) = clean(&language) {
        q.push(format!("language={}", urlencoding::encode(&x.to_lowercase())));
    }
    if let Some(x) = clean(&tag) {
        q.push(format!("tag={}", urlencoding::encode(&x.to_lowercase())));
    }
    if q.is_empty() {
        return Ok(vec![]);
    }
    let path = format!("stations/search?{}&{COMMON}&limit=100", q.join("&"));
    let v = api_get(&st, &path).await.map_err(|e| e.to_string())?;
    let list = clean_list(&v, 60);
    register(&list);
    Ok(list)
}

/// Station by id: registry, then favourites, then the API.
async fn resolve(st: &AppState, uuid: &str) -> Option<Station> {
    if let Some(x) = registry().lock().get(uuid).cloned() {
        return Some(x);
    }
    if let Some(x) = { let _g = FAV_LOCK.lock(); read_favs() }.into_iter().find(|x| x.uuid == uuid) {
        return Some(x);
    }
    let v = api_get(st, &format!("stations/byuuid/{}", urlencoding::encode(uuid))).await.ok()?;
    let x = v.as_array()?.iter().find_map(station_from)?;
    register(std::slice::from_ref(&x));
    Some(x)
}

/// Called when a station starts playing: Radio Browser asks clients to report a click.
pub fn on_play(st: Arc<AppState>, uuid: String) {
    tauri::async_runtime::spawn(async move {
        let _ = api_get(&st, &format!("url/{}", urlencoding::encode(&uuid))).await;
    });
}

// ---------------------------------------------------------------- now playing (ICY)

fn now_map() -> &'static Mutex<HashMap<String, String>> {
    static N: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    N.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Current ICY "StreamTitle" of a station that is being streamed (None when unknown).
#[tauri::command]
pub fn radio_now(uuid: String) -> Option<String> {
    now_map().lock().get(&uuid).cloned().filter(|t| !t.is_empty())
}

#[derive(PartialEq)]
enum IcyState {
    Audio,
    Len,
    Meta,
}

/// Removes ICY metadata blocks from a stream; audio bytes pass through untouched.
pub struct IcyStripper {
    interval: usize,
    to_next: usize,
    state: IcyState,
    meta: Vec<u8>,
    meta_left: usize,
}

impl IcyStripper {
    pub fn new(interval: usize) -> Self {
        Self { interval, to_next: interval, state: IcyState::Audio, meta: vec![], meta_left: 0 }
    }

    /// Feeds one chunk; appends audio to `out` and returns the newest stream title, if a block completed.
    pub fn feed(&mut self, data: &[u8], out: &mut Vec<u8>) -> Option<String> {
        let mut title = None;
        let mut i = 0;
        while i < data.len() {
            match self.state {
                IcyState::Audio => {
                    let take = self.to_next.min(data.len() - i);
                    out.extend_from_slice(&data[i..i + take]);
                    i += take;
                    self.to_next -= take;
                    if self.to_next == 0 {
                        self.state = IcyState::Len;
                    }
                }
                IcyState::Len => {
                    self.meta_left = data[i] as usize * 16;
                    i += 1;
                    self.meta.clear();
                    if self.meta_left == 0 {
                        self.state = IcyState::Audio;
                        self.to_next = self.interval;
                    } else {
                        self.state = IcyState::Meta;
                    }
                }
                IcyState::Meta => {
                    let take = self.meta_left.min(data.len() - i);
                    self.meta.extend_from_slice(&data[i..i + take]);
                    i += take;
                    self.meta_left -= take;
                    if self.meta_left == 0 {
                        if let Some(t) = parse_stream_title(&self.meta) {
                            title = Some(t);
                        }
                        self.state = IcyState::Audio;
                        self.to_next = self.interval;
                    }
                }
            }
        }
        title
    }
}

fn parse_stream_title(meta: &[u8]) -> Option<String> {
    let s = String::from_utf8(meta.to_vec()).unwrap_or_else(|_| meta.iter().map(|&b| b as char).collect());
    let rest = s.split("StreamTitle='").nth(1)?;
    let end = rest.find("';").or_else(|| rest.rfind('\''))?;
    Some(rest[..end].trim().trim_end_matches('\0').to_string())
}

// ---------------------------------------------------------------- stream proxy

async fn open_stream(st: &AppState, url: &str) -> Result<reqwest::Response> {
    let get = |c: &reqwest::Client| c.get(url).header(header::USER_AGENT, UA).header("Icy-MetaData", "1");
    // Direct first (radio hosts are rarely blocked); the proxy lane only when that fails.
    if let Ok(Ok(r)) = tokio::time::timeout(Duration::from_secs(8), get(direct()).send()).await {
        if r.status().is_success() {
            return Ok(r);
        }
    }
    let r = tokio::time::timeout(Duration::from_secs(15), get(&st.net.client()).send())
        .await
        .map_err(|_| anyhow!("station did not answer"))??;
    if !r.status().is_success() {
        return Err(anyhow!("station answered HTTP {}", r.status()));
    }
    Ok(r)
}

fn err_resp(code: StatusCode, msg: &str) -> Response {
    (code, [(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")], msg.to_string()).into_response()
}

/// `/radio/<uuid>`: relays a live station with CORS headers, stripping ICY metadata.
pub async fn serve_stream(st: Arc<AppState>, uuid: String) -> Response {
    let Some(station) = resolve(&st, &uuid).await else { return err_resp(StatusCode::NOT_FOUND, "unknown station") };
    if station.hls {
        return err_resp(StatusCode::UNSUPPORTED_MEDIA_TYPE, "HLS stations are not supported");
    }
    let resp = match open_stream(&st, &station.url).await {
        Ok(r) => r,
        Err(e) => return err_resp(StatusCode::BAD_GATEWAY, &e.to_string()),
    };
    let ct = resp.headers().get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("").to_lowercase();
    if ct.contains("mpegurl") || ct.contains("scpls") || ct.contains("text/html") || ct.contains("xml") {
        return err_resp(StatusCode::UNSUPPORTED_MEDIA_TYPE, "This station does not offer a plain audio stream");
    }
    let metaint = resp.headers().get("icy-metaint").and_then(|v| v.to_str().ok()).and_then(|v| v.trim().parse::<usize>().ok()).filter(|&m| m > 0);
    let mime = if ct.starts_with("audio/") || ct.starts_with("application/ogg") { ct.split(';').next().unwrap_or("audio/mpeg").to_string() } else { "audio/mpeg".into() };
    now_map().lock().remove(&uuid);
    let mut stripper = metaint.map(IcyStripper::new);
    let id = uuid.clone();
    let body = resp.bytes_stream().map(move |chunk| match chunk {
        Ok(b) => match stripper.as_mut() {
            Some(sp) => {
                let mut out = Vec::with_capacity(b.len());
                if let Some(t) = sp.feed(&b, &mut out) {
                    now_map().lock().insert(id.clone(), t);
                }
                Ok(Bytes::from(out))
            }
            None => Ok(b),
        },
        Err(e) => Err(std::io::Error::other(e)),
    });
    let mut r = Response::new(Body::from_stream(body));
    let h = r.headers_mut();
    if let Ok(v) = HeaderValue::from_str(&mime) {
        h.insert(header::CONTENT_TYPE, v);
    }
    h.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, HeaderValue::from_static("*"));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

// ---------------------------------------------------------------- station logos

fn art_host_ok(u: &url::Url) -> bool {
    if !matches!(u.scheme(), "http" | "https") {
        return false;
    }
    match u.host() {
        Some(url::Host::Domain(d)) => !(d == "localhost" || d.ends_with(".local") || d.ends_with(".internal")),
        Some(url::Host::Ipv4(ip)) => !(ip.is_loopback() || ip.is_private() || ip.is_link_local() || ip.is_unspecified()),
        Some(url::Host::Ipv6(ip)) => !(ip.is_loopback() || ip.is_unspecified()),
        None => false,
    }
}

fn sniff_image(b: &[u8], header_mime: &str) -> Option<String> {
    let m = if b.starts_with(&[0xFF, 0xD8]) {
        "image/jpeg"
    } else if b.starts_with(&[0x89, b'P', b'N', b'G']) {
        "image/png"
    } else if b.starts_with(b"GIF8") {
        "image/gif"
    } else if b.len() > 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        "image/webp"
    } else if b.starts_with(&[0, 0, 1, 0]) {
        "image/x-icon"
    } else if header_mime.starts_with("image/svg") {
        "image/svg+xml"
    } else {
        return None;
    };
    Some(m.into())
}

/// Station logo: fetched once (direct first, then the proxy lane), cached on disk. Returns (mime, bytes).
pub async fn fetch_art(st: &AppState, raw: &str) -> Result<(String, Vec<u8>)> {
    let url = url::Url::parse(raw)?;
    if !art_host_ok(&url) {
        return Err(anyhow!("host not allowed"));
    }
    let path = paths::image_cache_dir().join(format!("radio-{}", hex::encode(Sha256::digest(raw.as_bytes()))));
    if let Ok(b) = tokio::fs::read(&path).await {
        if let Some(p) = b.iter().position(|&x| x == b'\n') {
            return Ok((String::from_utf8_lossy(&b[..p]).into_owned(), b[p + 1..].to_vec()));
        }
    }
    let fetch = |c: reqwest::Client| {
        let u = url.clone();
        async move {
            let r = tokio::time::timeout(Duration::from_secs(10), c.get(u).header(header::USER_AGENT, UA).send()).await.map_err(|_| anyhow!("timeout"))??;
            if !r.status().is_success() {
                return Err(anyhow!("HTTP {}", r.status()));
            }
            let hm = r.headers().get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("").to_lowercase();
            if r.content_length().is_some_and(|l| l > 1_500_000) {
                return Err(anyhow!("too large"));
            }
            let b = tokio::time::timeout(Duration::from_secs(10), r.bytes()).await.map_err(|_| anyhow!("timeout"))??;
            if b.len() > 1_500_000 {
                return Err(anyhow!("too large"));
            }
            Ok::<_, anyhow::Error>((hm, b))
        }
    };
    let (hm, bytes) = match fetch(direct().clone()).await {
        Ok(x) => x,
        Err(_) => fetch(st.net.client()).await?,
    };
    let mime = sniff_image(&bytes, &hm).ok_or_else(|| anyhow!("not an image"))?;
    let mut file = mime.clone().into_bytes();
    file.push(b'\n');
    file.extend_from_slice(&bytes);
    let tmp = path.with_extension("tmp");
    tokio::fs::write(&tmp, &file).await?;
    tokio::fs::rename(&tmp, &path).await?;
    Ok((mime, bytes.to_vec()))
}

// ---------------------------------------------------------------- YouTube Music radios

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() < 80 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Artist radio queue (the artist page's own "Start radio" mix).
#[tauri::command]
pub async fn radio_artist(st: S<'_>, browse_id: String) -> Result<Vec<Item>, String> {
    if !valid_id(&browse_id) {
        return Err("bad artist id".into());
    }
    let v = st.yt.browse_json(json!({ "browseId": browse_id })).await.map_err(|e| e.to_string())?;
    let (vid, pid) = find_first(&v, "startRadioButton")
        .and_then(|b| find_first(b, "watchEndpoint"))
        .map(|w| {
            (
                w.get("videoId").and_then(Value::as_str).unwrap_or("").to_string(),
                w.get("playlistId").and_then(Value::as_str).unwrap_or("").to_string(),
            )
        })
        .unwrap_or_default();
    if pid.is_empty() {
        return Err("This artist has no radio".into());
    }
    st.yt.next(&vid, Some(&pid)).await.map_err(|e| e.to_string())
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Mood {
    pub title: String,
    pub color: Option<String>,
    pub params: String,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct MoodGroup {
    pub title: String,
    pub moods: Vec<Mood>,
}

pub fn parse_moods(v: &Value) -> Vec<MoodGroup> {
    let mut grids = vec![];
    find_all(v, "gridRenderer", &mut grids);
    let mut out = vec![];
    for g in grids {
        let title = text(at(g, &["header", "gridHeaderRenderer", "title"]));
        let moods: Vec<Mood> = g
            .get("items")
            .and_then(Value::as_array)
            .map(|a| a.as_slice())
            .unwrap_or(&[])
            .iter()
            .filter_map(|i| {
                let b = i.get("musicNavigationButtonRenderer")?;
                let ep = at(b, &["clickCommand", "browseEndpoint"])?;
                let params = ep.get("params").and_then(Value::as_str)?.to_string();
                let color = at(b, &["solid", "leftStripeColor"]).and_then(Value::as_u64).map(|c| format!("#{:06x}", c & 0xFFFFFF));
                Some(Mood { title: text(b.get("buttonText")), color, params })
            })
            .collect();
        if !moods.is_empty() {
            out.push(MoodGroup { title, moods });
        }
    }
    out
}

/// "Moods & moments" / "Genres" buttons of YouTube Music; cached 24 h.
#[tauri::command]
pub async fn radio_moods(st: S<'_>) -> Result<Vec<MoodGroup>, String> {
    let key = "moods";
    if let Some(o) = read_cache::<Vec<MoodGroupStored>>(key) {
        if now().saturating_sub(o.at) < DAY && !o.data.is_empty() {
            return Ok(o.data.into_iter().map(Into::into).collect());
        }
    }
    let v = st.yt.browse_json(json!({ "browseId": "FEmusic_moods_and_genres" })).await.map_err(|e| e.to_string())?;
    let groups = parse_moods(&v);
    if groups.is_empty() {
        return Err("YouTube Music returned no moods".into());
    }
    write_cache(key, &groups.iter().cloned().map(MoodGroupStored::from).collect::<Vec<_>>());
    Ok(groups)
}

// Plain mirror of MoodGroup for the disk cache (the public types only derive Serialize).
#[derive(Serialize, Deserialize, Clone)]
struct MoodGroupStored {
    title: String,
    moods: Vec<(String, Option<String>, String)>,
}

impl From<MoodGroup> for MoodGroupStored {
    fn from(g: MoodGroup) -> Self {
        Self { title: g.title, moods: g.moods.into_iter().map(|m| (m.title, m.color, m.params)).collect() }
    }
}

impl From<MoodGroupStored> for MoodGroup {
    fn from(g: MoodGroupStored) -> Self {
        Self { title: g.title, moods: g.moods.into_iter().map(|(title, color, params)| Mood { title, color, params }).collect() }
    }
}

/// Playlists of one mood / genre page (first few shelves only, to keep the UI light).
#[tauri::command]
pub async fn radio_mood(st: S<'_>, params: String) -> Result<Vec<Section>, String> {
    if params.is_empty() || params.len() > 300 || !params.chars().all(|c| c.is_ascii_alphanumeric() || "%-_=".contains(c)) {
        return Err("bad mood".into());
    }
    let v = st
        .yt
        .browse_json(json!({ "browseId": "FEmusic_moods_and_genres_category", "params": params }))
        .await
        .map_err(|e| e.to_string())?;
    let mut sections = vec![];
    collect_sections(&v, &mut sections);
    sections.retain(|s| !s.items.is_empty());
    sections.truncate(6);
    for s in &mut sections {
        s.items.truncate(14);
    }
    Ok(sections)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icy_strip_across_chunks() {
        // interval 4: AAAA <len=2 "StreamTitle='x';"+pad> BBBB <len=0> CC
        let mut meta = b"StreamTitle='Song - Artist';".to_vec();
        meta.resize(32, 0);
        let mut stream = b"AAAA".to_vec();
        stream.push(2);
        stream.extend_from_slice(&meta);
        stream.extend_from_slice(b"BBBB");
        stream.push(0);
        stream.extend_from_slice(b"CC");
        for chunk in [1usize, 3, 7, 1000] {
            let mut sp = IcyStripper::new(4);
            let mut out = vec![];
            let mut title = None;
            for c in stream.chunks(chunk) {
                if let Some(t) = sp.feed(c, &mut out) {
                    title = Some(t);
                }
            }
            assert_eq!(out, b"AAAABBBBCC", "chunk {chunk}");
            assert_eq!(title.as_deref(), Some("Song - Artist"), "chunk {chunk}");
        }
    }

    #[test]
    fn station_parse_and_clean() {
        let v = json!([
            {"stationuuid": "u1", "name": " Radio One ", "url": "http://a/x", "url_resolved": "https://a/stream", "favicon": "https://a/f.png", "hls": 0, "lastcheckok": 1, "votes": 5, "clickcount": 9, "tags": "pop,hits", "countrycode": "IR"},
            {"stationuuid": "u2", "name": "Radio One", "url_resolved": "https://b/stream", "hls": 0, "lastcheckok": 1},
            {"stationuuid": "u3", "name": "HLS one", "url_resolved": "https://c/live.m3u8", "hls": 1, "lastcheckok": 1},
            {"stationuuid": "u4", "name": "Dead", "url_resolved": "https://d/s", "lastcheckok": 0},
            {"stationuuid": "u5", "name": "NoUrl", "url_resolved": "", "url": "ftp://x", "lastcheckok": 1}
        ]);
        let l = clean_list(&v, 10);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].name, "Radio One");
        assert_eq!(l[0].url, "https://a/stream");
        assert_eq!(l[0].favicon, "https://a/f.png");
        assert_eq!(l[0].clickcount, 9);
        assert!(station_from(&v[2]).unwrap().hls);
    }

    #[test]
    fn moods_parse() {
        let v = json!({"contents": [{"gridRenderer": {
            "header": {"gridHeaderRenderer": {"title": {"runs": [{"text": "Moods & moments"}]}}},
            "items": [
                {"musicNavigationButtonRenderer": {"buttonText": {"runs": [{"text": "Chill"}]}, "solid": {"leftStripeColor": 4283215696u64},
                  "clickCommand": {"browseEndpoint": {"browseId": "FEmusic_moods_and_genres_category", "params": "ggMPOg1uX1ZO"}}}},
                {"musicNavigationButtonRenderer": {"buttonText": {"runs": [{"text": "Broken"}]}}}
            ]}}]});
        let g = parse_moods(&v);
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].moods.len(), 1);
        assert_eq!(g[0].moods[0].title, "Chill");
        assert_eq!(g[0].moods[0].params, "ggMPOg1uX1ZO");
        assert!(g[0].moods[0].color.as_deref().unwrap().starts_with('#'));
    }

    #[test]
    fn art_guard() {
        let ok = |s: &str| art_host_ok(&url::Url::parse(s).unwrap());
        assert!(ok("https://example.com/a.png"));
        assert!(!ok("http://127.0.0.1/a.png"));
        assert!(!ok("http://192.168.1.2/a.png"));
        assert!(!ok("http://localhost/a.png"));
        assert!(!ok("file:///c:/x.png"));
    }

    #[test]
    fn title_parse() {
        assert_eq!(parse_stream_title(b"StreamTitle='A - B';StreamUrl='';").as_deref(), Some("A - B"));
        assert_eq!(parse_stream_title(b"StreamTitle='It's fine';").as_deref(), Some("It's fine"));
        assert_eq!(parse_stream_title(b"nothing"), None);
    }

    /// Manual: NAVA_MOODS=<file> parses a saved FEmusic_moods_and_genres response.
    #[test]
    #[ignore]
    fn live_moods() {
        let f = std::env::var("NAVA_MOODS").unwrap();
        let g = parse_moods(&serde_json::from_slice(&std::fs::read(f).unwrap()).unwrap());
        for x in &g {
            println!("{}: {} -> {:?}", x.title, x.moods.len(), x.moods.first().map(|m| (&m.title, &m.color)));
        }
        assert!(!g.is_empty());
    }
}
