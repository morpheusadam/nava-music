//! Personal music servers that speak the Subsonic API (Navidrome, Gonic, Airsonic...).
//! Written from the public API docs (subsonic.org/pages/api.jsp, opensubsonic.netlify.app); Feishin was only
//! looked at as a reference for which endpoints a desktop player needs.
//!
//! - Always connects DIRECTLY (LAN servers, never through the app's proxy lanes).
//! - The password lives only in Windows Credential Manager ("Nava" / "subsonic:<server id>"); requests use
//!   token auth (md5(password + random salt)), so the password itself never goes on the wire or into logs.
//! - Track ids: "srv:<server id>:<song id>", cover ids: "srv-art:<server id>:<cover id>". Audio and covers
//!   are served through the loopback server (/srv, /srvart) with Range passthrough.
use std::sync::OnceLock;
use std::time::Duration;

use anyhow::{anyhow, Result};
use rand::Rng;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::innertube::{Collection, Item, Ref};

pub const PREFIX: &str = "srv:";
pub const ART_PREFIX: &str = "srv-art:";
const API_VERSION: &str = "1.16.1";
const CLIENT: &str = "Nava";

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct ServerCfg {
    pub id: String,
    pub name: String,
    pub url: String,
    pub username: String,
    /// "" = original file, else "opus" | "mp3" (server-side transcoding)
    pub transcode: String,
    /// kbps for transcoding (0 = server default)
    pub bitrate: u32,
    /// Report plays back to the server (scrobble).
    pub scrobble: bool,
}

fn client() -> &'static reqwest::Client {
    static C: OnceLock<reqwest::Client> = OnceLock::new();
    C.get_or_init(|| {
        reqwest::Client::builder()
            .no_proxy()
            .connect_timeout(Duration::from_secs(6))
            .user_agent("Nava/0.1")
            .build()
            .unwrap_or_default()
    })
}

pub fn client_direct() -> &'static reqwest::Client {
    client()
}

fn kr_name(id: &str) -> String {
    format!("subsonic:{id}")
}

pub fn set_password(id: &str, password: &str) -> Result<()> {
    crate::auth::kr_set(&kr_name(id), password)
}

pub fn has_password(id: &str) -> bool {
    crate::auth::kr_get(&kr_name(id)).is_some()
}

pub fn delete_password(id: &str) {
    crate::auth::kr_del(&kr_name(id));
}

pub fn safe_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 128 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
}

pub fn base(url: &str) -> String {
    let u = url.trim().trim_end_matches('/');
    let u = if u.starts_with("http://") || u.starts_with("https://") { u.to_string() } else { format!("http://{u}") };
    u.trim_end_matches("/rest").to_string()
}

/// Query string with token auth (fresh salt each call).
fn auth_query(cfg: &ServerCfg, password: &str) -> String {
    let salt: String = rand::thread_rng().sample_iter(&rand::distributions::Alphanumeric).take(12).map(char::from).collect();
    let token = hex::encode(md5(format!("{password}{salt}").as_bytes()));
    format!("u={}&t={token}&s={salt}&v={API_VERSION}&c={CLIENT}&f=json", urlencoding::encode(&cfg.username))
}

pub fn endpoint_url(cfg: &ServerCfg, endpoint: &str, extra: &[(&str, String)]) -> Result<String> {
    let pw = crate::auth::kr_get(&kr_name(&cfg.id)).ok_or_else(|| anyhow!("No password saved for {}", cfg.name))?;
    Ok(endpoint_url_with(cfg, &pw, endpoint, extra))
}

fn endpoint_url_with(cfg: &ServerCfg, pw: &str, endpoint: &str, extra: &[(&str, String)]) -> String {
    let mut u = format!("{}/rest/{endpoint}?{}", base(&cfg.url), auth_query(cfg, pw));
    for (k, v) in extra {
        u.push('&');
        u.push_str(k);
        u.push('=');
        u.push_str(&urlencoding::encode(v));
    }
    u
}

async fn call_url(url: &str) -> Result<Value> {
    let r = client().get(url).timeout(Duration::from_secs(20)).send().await.map_err(|e| anyhow!("server unreachable: {}", e.without_url()))?;
    if !r.status().is_success() {
        return Err(anyhow!("server answered HTTP {}", r.status().as_u16()));
    }
    let v: Value = r.json().await.map_err(|_| anyhow!("not a Subsonic server (no JSON answer)"))?;
    let resp = v.get("subsonic-response").cloned().ok_or_else(|| anyhow!("not a Subsonic server"))?;
    if resp.get("status").and_then(Value::as_str) != Some("ok") {
        let msg = resp.pointer("/error/message").and_then(Value::as_str).unwrap_or("request failed");
        return Err(anyhow!("{msg}"));
    }
    Ok(resp)
}

async fn call(cfg: &ServerCfg, endpoint: &str, extra: &[(&str, String)]) -> Result<Value> {
    call_url(&endpoint_url(cfg, endpoint, extra)?).await
}

/// Test a connection with a password that is not stored yet. Returns "Navidrome 0.64.2" style text.
pub async fn ping_with(cfg: &ServerCfg, password: &str) -> Result<String> {
    let v = call_url(&endpoint_url_with(cfg, password, "ping", &[])).await?;
    let kind = v.get("type").and_then(Value::as_str).unwrap_or("Subsonic");
    let ver = v.get("serverVersion").and_then(Value::as_str).or_else(|| v.get("version").and_then(Value::as_str)).unwrap_or("");
    let mut k = kind.to_string();
    if let Some(f) = k.get(..1) {
        k = f.to_uppercase() + &k[1..];
    }
    Ok(format!("{k} {ver}").trim().to_string())
}

// ---------------------------------------------------------------- mapping

fn s(v: &Value, k: &str) -> String {
    match v.get(k) {
        Some(Value::String(x)) => x.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

fn arr<'a>(v: &'a Value, path: &str) -> Vec<&'a Value> {
    match v.pointer(path) {
        Some(Value::Array(a)) => a.iter().collect(),
        Some(o @ Value::Object(_)) => vec![o],
        _ => vec![],
    }
}

fn art(cfg: &ServerCfg, cover: &str) -> Option<String> {
    (!cover.is_empty() && safe_id(cover)).then(|| format!("{ART_PREFIX}{}:{cover}", cfg.id))
}

pub fn browse(cfg: &ServerCfg, kind: &str, id: &str) -> String {
    format!("{PREFIX}{}:{kind}:{id}", cfg.id)
}

pub fn song(cfg: &ServerCfg, v: &Value) -> Item {
    let id = s(v, "id");
    let artist = s(v, "artist");
    let artist_id = s(v, "artistId");
    let album = s(v, "album");
    let album_id = s(v, "albumId");
    Item {
        kind: "song".into(),
        title: s(v, "title"),
        subtitle: artist.clone(),
        video_id: Some(format!("{PREFIX}{}:{id}", cfg.id)),
        browse_id: None,
        playlist_id: None,
        artists: vec![Ref { name: artist, id: (!artist_id.is_empty()).then(|| browse(cfg, "artist", &artist_id)) }],
        album: (!album.is_empty()).then(|| Ref { name: album, id: (!album_id.is_empty()).then(|| browse(cfg, "album", &album_id)) }),
        duration: v.get("duration").and_then(Value::as_u64).map(|d| d as u32),
        thumbnail: art(cfg, &s(v, "coverArt")),
        cached: false,
    }
}

fn album_item(cfg: &ServerCfg, v: &Value) -> Item {
    let artist = s(v, "artist");
    let year = s(v, "year");
    Item {
        kind: "album".into(),
        title: if s(v, "name").is_empty() { s(v, "title") } else { s(v, "name") },
        subtitle: [artist.as_str(), year.as_str()].iter().filter(|x| !x.is_empty()).cloned().collect::<Vec<_>>().join(" • "),
        browse_id: Some(browse(cfg, "album", &s(v, "id"))),
        artists: vec![Ref { name: artist, id: Some(browse(cfg, "artist", &s(v, "artistId"))).filter(|_| !s(v, "artistId").is_empty()) }],
        thumbnail: art(cfg, &s(v, "coverArt")),
        ..Default::default()
    }
}

fn artist_item(cfg: &ServerCfg, v: &Value) -> Item {
    let n = v.get("albumCount").and_then(Value::as_u64).unwrap_or(0);
    Item {
        kind: "artist".into(),
        title: s(v, "name"),
        subtitle: format!("{n} album{}", if n == 1 { "" } else { "s" }),
        browse_id: Some(browse(cfg, "artist", &s(v, "id"))),
        thumbnail: art(cfg, &s(v, "coverArt")),
        ..Default::default()
    }
}

fn playlist_item(cfg: &ServerCfg, v: &Value) -> Item {
    let n = v.get("songCount").and_then(Value::as_u64).unwrap_or(0);
    Item {
        kind: "playlist".into(),
        title: s(v, "name"),
        subtitle: format!("{n} songs{}", if s(v, "owner").is_empty() { String::new() } else { format!(" • {}", s(v, "owner")) }),
        browse_id: Some(browse(cfg, "playlist", &s(v, "id"))),
        thumbnail: art(cfg, &s(v, "coverArt")),
        ..Default::default()
    }
}

// ---------------------------------------------------------------- browsing

pub async fn artists(cfg: &ServerCfg) -> Result<Vec<Item>> {
    let v = call(cfg, "getArtists", &[]).await?;
    Ok(arr(&v, "/artists/index").into_iter().flat_map(|ix| arr(ix, "/artist")).map(|a| artist_item(cfg, a)).collect())
}

/// type: newest | recent | frequent | random | alphabeticalByName | starred
pub async fn albums(cfg: &ServerCfg, kind: &str, offset: u32) -> Result<Vec<Item>> {
    let v = call(cfg, "getAlbumList2", &[("type", kind.to_string()), ("size", "60".into()), ("offset", offset.to_string())]).await?;
    Ok(arr(&v, "/albumList2/album").into_iter().map(|a| album_item(cfg, a)).collect())
}

/// Random songs from the whole server library (MIX). Short timeout: an unreachable server is skipped.
pub async fn random_songs(cfg: &ServerCfg, size: u32) -> Result<Vec<Item>> {
    let url = endpoint_url(cfg, "getRandomSongs", &[("size", size.to_string())])?;
    let v = tokio::time::timeout(Duration::from_secs(5), call_url(&url)).await.map_err(|_| anyhow!("server unreachable (timeout)"))??;
    Ok(arr(&v, "/randomSongs/song").into_iter().map(|s| song(cfg, s)).collect())
}

pub async fn playlists(cfg: &ServerCfg) -> Result<Vec<Item>> {
    let v = call(cfg, "getPlaylists", &[]).await?;
    Ok(arr(&v, "/playlists/playlist").into_iter().map(|a| playlist_item(cfg, a)).collect())
}

pub async fn album(cfg: &ServerCfg, id: &str) -> Result<Collection> {
    let v = call(cfg, "getAlbum", &[("id", id.to_string())]).await?;
    let a = v.get("album").ok_or_else(|| anyhow!("album not found"))?;
    let tracks: Vec<Item> = arr(a, "/song").into_iter().map(|t| song(cfg, t)).collect();
    Ok(Collection {
        id: browse(cfg, "album", id),
        kind: "album".into(),
        title: s(a, "name"),
        subtitle: s(a, "artist"),
        second_subtitle: format!("{} songs{}", tracks.len(), if s(a, "year").is_empty() { String::new() } else { format!(" • {}", s(a, "year")) }),
        description: String::new(),
        thumbnail: art(cfg, &s(a, "coverArt")),
        playlist_id: None,
        tracks,
    })
}

pub async fn playlist(cfg: &ServerCfg, id: &str) -> Result<Collection> {
    let v = call(cfg, "getPlaylist", &[("id", id.to_string())]).await?;
    let p = v.get("playlist").ok_or_else(|| anyhow!("playlist not found"))?;
    let tracks: Vec<Item> = arr(p, "/entry").into_iter().map(|t| song(cfg, t)).collect();
    Ok(Collection {
        id: browse(cfg, "playlist", id),
        kind: "playlist".into(),
        title: s(p, "name"),
        subtitle: s(p, "owner"),
        second_subtitle: format!("{} songs", tracks.len()),
        description: s(p, "comment"),
        thumbnail: art(cfg, &s(p, "coverArt")),
        playlist_id: None,
        tracks,
    })
}

/// Artist page as a collection: all songs of all albums is too heavy, so albums come back as `albums`
/// and the top songs (getTopSongs, when the server has them) as tracks.
pub async fn artist(cfg: &ServerCfg, id: &str) -> Result<(Collection, Vec<Item>)> {
    let v = call(cfg, "getArtist", &[("id", id.to_string())]).await?;
    let a = v.get("artist").ok_or_else(|| anyhow!("artist not found"))?;
    let albums: Vec<Item> = arr(a, "/album").into_iter().map(|x| album_item(cfg, x)).collect();
    let name = s(a, "name");
    let mut tracks = vec![];
    if let Ok(t) = call(cfg, "getTopSongs", &[("artist", name.clone()), ("count", "20".into())]).await {
        tracks = arr(&t, "/topSongs/song").into_iter().map(|x| song(cfg, x)).collect();
    }
    if tracks.is_empty() {
        if let Some(first) = albums.first().and_then(|x| x.browse_id.clone()) {
            if let Some(aid) = first.rsplit(':').next() {
                if let Ok(c) = album(cfg, aid).await {
                    tracks = c.tracks;
                }
            }
        }
    }
    Ok((
        Collection {
            id: browse(cfg, "artist", id),
            kind: "artist".into(),
            title: name,
            subtitle: format!("{} albums", albums.len()),
            thumbnail: art(cfg, &s(a, "coverArt")),
            tracks,
            ..Default::default()
        },
        albums,
    ))
}

#[derive(Debug, Serialize, Default)]
pub struct SearchResult {
    pub artists: Vec<Item>,
    pub albums: Vec<Item>,
    pub songs: Vec<Item>,
}

pub async fn search(cfg: &ServerCfg, q: &str) -> Result<SearchResult> {
    let v = call(cfg, "search3", &[("query", q.to_string()), ("artistCount", "12".into()), ("albumCount", "18".into()), ("songCount", "50".into())]).await?;
    Ok(SearchResult {
        artists: arr(&v, "/searchResult3/artist").into_iter().map(|a| artist_item(cfg, a)).collect(),
        albums: arr(&v, "/searchResult3/album").into_iter().map(|a| album_item(cfg, a)).collect(),
        songs: arr(&v, "/searchResult3/song").into_iter().map(|a| song(cfg, a)).collect(),
    })
}

pub fn stream_url(cfg: &ServerCfg, song_id: &str) -> Result<String> {
    let mut extra: Vec<(&str, String)> = vec![("id", song_id.to_string())];
    if !cfg.transcode.is_empty() {
        extra.push(("format", cfg.transcode.clone()));
        if cfg.bitrate > 0 {
            extra.push(("maxBitRate", cfg.bitrate.to_string()));
        }
    } else {
        extra.push(("format", "raw".into()));
    }
    endpoint_url(cfg, "stream", &extra)
}

pub fn cover_url(cfg: &ServerCfg, cover: &str, size: u32) -> Result<String> {
    endpoint_url(cfg, "getCoverArt", &[("id", cover.to_string()), ("size", size.to_string())])
}

pub async fn scrobble(cfg: &ServerCfg, song_id: &str, submission: bool) -> Result<()> {
    let time = (crate::auth::now() * 1000).to_string();
    call(cfg, "scrobble", &[("id", song_id.to_string()), ("submission", submission.to_string()), ("time", time)]).await.map(|_| ())
}

pub fn find(st: &crate::state::AppState, id: &str) -> Option<ServerCfg> {
    st.settings.read().servers.iter().find(|c| c.id == id).cloned()
}

/// Cover art from the server, cached on disk (also used for the Windows media overlay).
pub async fn cover_file(cfg: &ServerCfg, cover: &str) -> Result<std::path::PathBuf> {
    if !safe_id(cover) {
        return Err(anyhow!("bad cover id"));
    }
    let path = crate::paths::image_cache_dir().join(format!("srv-{}-{}", hex::encode(cfg.id.as_bytes()), hex::encode(cover.as_bytes())));
    if path.exists() {
        return Ok(path);
    }
    let r = client().get(cover_url(cfg, cover, 600)?).timeout(Duration::from_secs(20)).send().await.map_err(|e| anyhow!("cover: {}", e.without_url()))?;
    if !r.status().is_success() {
        return Err(anyhow!("cover HTTP {}", r.status().as_u16()));
    }
    let b = r.bytes().await?;
    if b.len() < 64 || b.starts_with(b"{") {
        return Err(anyhow!("no cover"));
    }
    let tmp = path.with_extension("tmp");
    tokio::fs::write(&tmp, &b).await?;
    tokio::fs::rename(&tmp, &path).await?;
    Ok(path)
}

/// Splits "srv:<server>:<rest>" into (server id, rest).
pub fn split(id: &str) -> Option<(&str, &str)> {
    id.strip_prefix(PREFIX).or_else(|| id.strip_prefix(ART_PREFIX))?.split_once(':')
}

// ---------------------------------------------------------------- md5 (RFC 1321), for Subsonic token auth

pub fn md5(input: &[u8]) -> [u8; 16] {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10, 15,
        21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    let k: Vec<u32> = (0..64).map(|i| ((i as f64 + 1.0).sin().abs() * 4294967296.0) as u32).collect();
    let (mut a0, mut b0, mut c0, mut d0) = (0x67452301u32, 0xefcdab89u32, 0x98badcfeu32, 0x10325476u32);
    let mut msg = input.to_vec();
    let bit_len = (input.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_le_bytes());
    for chunk in msg.chunks(64) {
        let m: Vec<u32> = chunk.chunks(4).map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]])).collect();
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | (!b & d), i),
                16..=31 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let f2 = f.wrapping_add(a).wrapping_add(k[i]).wrapping_add(m[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(f2.rotate_left(S[i]));
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }
    let mut out = [0u8; 16];
    out[..4].copy_from_slice(&a0.to_le_bytes());
    out[4..8].copy_from_slice(&b0.to_le_bytes());
    out[8..12].copy_from_slice(&c0.to_le_bytes());
    out[12..].copy_from_slice(&d0.to_le_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn md5_vectors() {
        assert_eq!(hex::encode(md5(b"")), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(hex::encode(md5(b"The quick brown fox jumps over the lazy dog")), "9e107d9d372bb6826bd81d3542a419d6");
        // Subsonic docs example: password "sesame", salt "c19b2d"
        assert_eq!(hex::encode(md5(b"sesamec19b2d")), "26719a1196d2a940705a59634eb18eab");
    }

    #[test]
    fn ids_and_urls() {
        assert_eq!(base("fedora.local:4533/"), "http://fedora.local:4533");
        assert_eq!(base("http://x:4533/rest"), "http://x:4533");
        assert_eq!(split("srv:home:abc123"), Some(("home", "abc123")));
        assert_eq!(split("srv-art:home:al-1"), Some(("home", "al-1")));
        let cfg = ServerCfg { id: "home".into(), username: "me".into(), url: "fedora.local:4533".into(), ..Default::default() };
        let u = endpoint_url_with(&cfg, "pw", "ping", &[("id", "a b".into())]);
        assert!(u.starts_with("http://fedora.local:4533/rest/ping?u=me&t="));
        assert!(u.ends_with("&id=a%20b") && !u.contains("pw&"));
        let it = song(&cfg, &serde_json::json!({"id": "s1", "title": "T", "artist": "A", "artistId": "ar1", "album": "Al", "albumId": "al1", "duration": 200, "coverArt": "al-1"}));
        assert_eq!(it.video_id.as_deref(), Some("srv:home:s1"));
        assert_eq!(it.thumbnail.as_deref(), Some("srv-art:home:al-1"));
        assert_eq!(it.album.and_then(|a| a.id).as_deref(), Some("srv:home:album:al1"));
    }
}
