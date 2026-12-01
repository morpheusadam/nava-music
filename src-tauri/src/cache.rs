//! Audio cache: SQLite index + background chunked downloads that the loopback
//! server can stream while they grow. Fully cached tracks need zero network.
use std::collections::HashMap;
use std::io::{Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use anyhow::{anyhow, Result};
use futures_util::StreamExt;
use parking_lot::{Mutex, RwLock};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tokio::sync::watch;

use crate::auth::now;
use crate::innertube::Item;
use crate::net::Net;
use crate::paths;
use crate::player;
use crate::settings::Settings;

pub const CHUNK: u64 = 4 * 1024 * 1024;
/// Concurrent background pre-resolves (each one races 2 lanes in the yt-dlp worker).
const PRERESOLVE_SLOTS: usize = 2;
/// First chunk: when the audio server has not sent a body byte by then, a duplicate request is raced.
const HEDGE_MS: u64 = 1500;

type ByteStream = std::pin::Pin<Box<dyn futures_util::Stream<Item = reqwest::Result<axum::body::Bytes>> + Send>>;

/// An answered chunk request; for the first chunk the first body bytes are already read (`first`).
struct Opened {
    status: reqwest::StatusCode,
    range_total: Option<u64>,
    len: Option<u64>,
    stream: ByteStream,
    first: Option<axum::body::Bytes>,
}

/// Sends a chunk request; with `read_first` it also waits for the first body bytes (that is what playback needs).
async fn open_chunk<F>(send: F, read_first: bool) -> Result<Opened>
where
    F: std::future::Future<Output = Result<reqwest::Response>>,
{
    let r = send.await?;
    let status = r.status();
    let range_total = r.headers().get("content-range").and_then(|v| v.to_str().ok()).and_then(|s| s.rsplit('/').next()).and_then(|s| s.parse().ok());
    let len = r.content_length();
    let mut stream: ByteStream = Box::pin(r.bytes_stream());
    let mut first = None;
    if read_first && status.is_success() {
        match stream.next().await {
            Some(Ok(b)) => first = Some(b),
            Some(Err(e)) => return Err(anyhow!("first bytes failed: {e}")),
            None => return Err(anyhow!("empty audio response")),
        }
    }
    Ok(Opened { status, range_total, len, stream, first })
}

/// Hedged first chunk: starts `go` now and again after `delay`; takes the first that delivers body bytes
/// (or any HTTP status). A network error on one waits for the other.
async fn hedged_open<F, Fut>(go: F, delay: Duration) -> (Result<Opened>, bool)
where
    F: Fn() -> Fut,
    Fut: std::future::Future<Output = Result<reqwest::Response>>,
{
    let a = open_chunk(go(), true);
    let b = async {
        tokio::time::sleep(delay).await;
        open_chunk(go(), true).await
    };
    tokio::pin!(a, b);
    tokio::select! {
        r = &mut a => match r {
            Ok(o) => (Ok(o), false),
            Err(e) => {
                tracing::debug!("first chunk request failed ({e}); waiting for the hedged one");
                (b.await, true)
            }
        },
        r = &mut b => match r {
            Ok(o) => (Ok(o), true),
            Err(_) => (a.await, false),
        },
    }
}

#[derive(Debug, Clone, Default)]
pub struct Progress {
    pub total: u64,
    pub written: u64,
    pub done: bool,
    pub error: Option<String>,
}

pub struct Transfer {
    pub video_id: String,
    pub path: PathBuf,
    pub mime: RwLock<String>,
    pub tx: watch::Sender<Progress>,
}

#[derive(Debug, Clone)]
pub struct CachedFile {
    pub path: PathBuf,
    pub mime: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheStats {
    pub tracks: u64,
    pub bytes: u64,
    pub limit_bytes: u64,
    pub network_bytes: u64,
    pub saved_bytes: u64,
}

pub struct Cache {
    db: Mutex<Connection>,
    active: Mutex<HashMap<String, Arc<Transfer>>>,
    net: Arc<Net>,
    settings: Arc<RwLock<Settings>>,
    app: OnceLock<AppHandle>,
    yt: OnceLock<crate::innertube::InnerTube>,
}

impl Cache {
    pub fn open(net: Arc<Net>, settings: Arc<RwLock<Settings>>) -> Result<Self> {
        let conn = Connection::open(paths::db_path())?;
        conn.execute_batch(
            "PRAGMA journal_mode=WAL;
             CREATE TABLE IF NOT EXISTS tracks (
                video_id TEXT PRIMARY KEY,
                title TEXT NOT NULL DEFAULT '',
                artists TEXT NOT NULL DEFAULT '',
                album TEXT NOT NULL DEFAULT '',
                duration INTEGER,
                thumbnail TEXT,
                meta_json TEXT,
                file TEXT,
                mime TEXT,
                itag INTEGER,
                size INTEGER NOT NULL DEFAULT 0,
                complete INTEGER NOT NULL DEFAULT 0,
                added INTEGER NOT NULL DEFAULT 0,
                last_access INTEGER NOT NULL DEFAULT 0,
                play_count INTEGER NOT NULL DEFAULT 0
             );
             CREATE TABLE IF NOT EXISTS stats (key TEXT PRIMARY KEY, value INTEGER NOT NULL DEFAULT 0);
             CREATE TABLE IF NOT EXISTS likes (video_id TEXT PRIMARY KEY, meta_json TEXT NOT NULL, liked_at INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS kv (key TEXT PRIMARY KEY, value TEXT NOT NULL, at INTEGER NOT NULL);",
        )?;
        let cache = Self { db: Mutex::new(conn), active: Mutex::new(HashMap::new()), net, settings, app: OnceLock::new(), yt: OnceLock::new() };
        cache.cleanup_partials();
        Ok(cache)
    }

    pub fn set_app(&self, app: AppHandle) {
        let _ = self.app.set(app);
    }

    /// InnerTube client used to find song counterparts when a video cannot be played.
    pub fn set_yt(&self, yt: crate::innertube::InnerTube) {
        let _ = self.yt.set(yt);
    }

    /// Remembered playback failure (region/rights block) from the last 7 days.
    pub fn unavailable(&self, id: &str) -> Option<String> {
        let v = self.kv_get(&format!("fail:{id}"))?;
        let (ts, reason) = v.split_once('|')?;
        let ts: u64 = ts.parse().ok()?;
        (now().saturating_sub(ts) < 7 * 86_400).then(|| reason.to_string())
    }

    pub fn unavailable_ids(&self) -> Vec<String> {
        let db = self.db.lock();
        let cut = now().saturating_sub(7 * 86_400) as i64;
        let Ok(mut st) = db.prepare("SELECT substr(key,6) FROM kv WHERE key LIKE 'fail:%' AND at > ?1") else { return vec![] };
        st.query_map(params![cut], |r| r.get::<_, String>(0)).map(|r| r.flatten().collect()).unwrap_or_default()
    }

    /// Drops failure rows that were not real region blocks (older builds counted format errors as unavailable).
    pub fn purge_false_unavailable(&self) {
        let n = self.db.lock().execute("DELETE FROM kv WHERE key LIKE 'fail:%' AND (value LIKE '%equested format%' OR value LIKE '%not a bot%' OR value LIKE '%timed out%')", []).unwrap_or(0);
        if n > 0 {
            tracing::info!("cleared {n} stale playback-failure records");
        }
    }

    pub fn clear_unavailable(&self, id: &str) {
        let _ = self.db.lock().execute("DELETE FROM kv WHERE key=?1", params![format!("fail:{id}")]);
    }

    /// Song (ATV) counterpart from the watch panel, remembered per track ("" = none).
    async fn counterpart(&self, id: &str) -> Option<String> {
        if let Some(a) = self.kv_get(&format!("alt:{id}")) {
            return (!a.is_empty()).then_some(a);
        }
        let yt = self.yt.get()?;
        match yt.counterpart(id).await {
            Ok(a) => {
                self.kv_set(&format!("alt:{id}"), a.as_deref().unwrap_or(""));
                a
            }
            Err(e) => {
                tracing::warn!("counterpart lookup for {id} failed: {e}");
                None
            }
        }
    }

    /// Counterpart, else a Songs-search match on title + artist with duration within 5 s.
    async fn find_alt(&self, id: &str) -> Option<String> {
        if let Some(a) = self.counterpart(id).await {
            return Some(a);
        }
        let yt = self.yt.get()?;
        let m = self.meta(id)?;
        let artist = m.artists.first().map(|a| a.name.clone()).unwrap_or_default();
        let found = yt.song_match(&m.title, &artist, m.duration, id).await.unwrap_or_else(|e| {
            tracing::warn!("song search for {id} failed: {e}");
            None
        });
        if let Some(a) = &found {
            self.kv_set(&format!("alt:{id}"), a);
        }
        found
    }

    /// Resolves 	arget; when that fails for the original track, switches to its song counterpart.
    async fn resolve_any(&self, id: &str, target: &mut String, quality: &str, native: bool) -> Result<player::StreamInfo> {
        let err = match player::resolve(&self.net, target, quality, native).await {
            Ok(s) => return Ok(s),
            Err(e) => e,
        };
        tracing::warn!("resolve {target} failed: {err}");
        if target.as_str() == id {
            if let Some(alt) = self.find_alt(id).await {
                tracing::info!("{id}: playing song counterpart {alt}");
                *target = alt.clone();
                match player::resolve(&self.net, &alt, quality, true).await {
                    Ok(s) => return Ok(s),
                    Err(e) => tracing::warn!("counterpart {alt} failed too: {e}"),
                }
            }
        }
        if player::is_unavailable(&err.to_string()) {
            self.kv_set(&format!("fail:{id}"), &format!("{}|{}", now(), err.to_string().replace('|', " ")));
        }
        Err(err)
    }

    /// Resolves the stream URL ahead of time (next in queue, hovered card) so a later play starts at once.
    /// At most `PRERESOLVE_SLOTS` run at once, and they wait while a user-started play is resolving.
    pub async fn preresolve(self: &Arc<Self>, id: &str) {
        static SLOTS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(PRERESOLVE_SLOTS);
        if self.unavailable(id).is_some() || self.cached(id).is_some() || self.active.lock().contains_key(id) {
            return;
        }
        let Ok(Ok(_permit)) = tokio::time::timeout(Duration::from_secs(20), SLOTS.acquire()).await else {
            tracing::debug!("pre-resolve {id} dropped (busy)");
            return;
        };
        // User plays first: wait (up to 15 s) until no foreground resolve is running.
        let mut waited = 0;
        while player::foreground_busy() && waited < 75 {
            tokio::time::sleep(Duration::from_millis(200)).await;
            waited += 1;
        }
        if self.cached(id).is_some() || self.active.lock().contains_key(id) {
            return;
        }
        let quality = self.settings.read().quality.clone();
        let mut target = id.to_string();
        if self.meta(id).is_some_and(|m| m.kind == "video") {
            if let Ok(Some(a)) = tokio::time::timeout(Duration::from_secs(3), self.counterpart(id)).await {
                target = a;
            }
        }
        if player::cached_url(&target, &quality).is_none() {
            match player::resolve_background(&self.net, &target, &quality).await {
                Ok(_) => tracing::info!("pre-resolved {id}"),
                Err(e) => tracing::warn!("pre-resolve {id} failed: {e}"),
            }
        }
    }

    /// Removes files of downloads that never completed (e.g. app closed mid-download).
    fn cleanup_partials(&self) {
        let db = self.db.lock();
        let complete: std::collections::HashSet<String> = db
            .prepare("SELECT file FROM tracks WHERE complete=1 AND file IS NOT NULL")
            .and_then(|mut s| s.query_map([], |r| r.get::<_, String>(0)).map(|rows| rows.flatten().collect()))
            .unwrap_or_default();
        if let Ok(rd) = std::fs::read_dir(paths::audio_cache_dir()) {
            for e in rd.flatten() {
                let p = e.path().to_string_lossy().into_owned();
                if !complete.contains(&p) {
                    let _ = std::fs::remove_file(e.path());
                }
            }
        }
        let _ = db.execute("UPDATE tracks SET complete=0, size=0, file=NULL WHERE complete=0", []);
    }

    fn add_stat(&self, key: &str, n: u64) {
        let _ = self.db.lock().execute(
            "INSERT INTO stats(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=value+?2",
            params![key, n as i64],
        );
    }

    pub fn note_served_from_cache(&self, bytes: u64) {
        self.add_stat("saved_bytes", bytes);
    }

    /// Small persistent key/value store (lyrics and translations, so replays cost no data).
    pub fn kv_get(&self, key: &str) -> Option<String> {
        self.db.lock().query_row("SELECT value FROM kv WHERE key=?1", params![key], |r| r.get(0)).optional().ok().flatten()
    }

    pub fn kv_set(&self, key: &str, value: &str) {
        let _ = self.db.lock().execute(
            "INSERT INTO kv(key,value,at) VALUES(?1,?2,?3) ON CONFLICT(key) DO UPDATE SET value=?2, at=?3",
            params![key, value, now() as i64],
        );
    }

    /// Local favorites (work signed out; synced to YouTube when signed in).
    pub fn set_like(&self, item: &Item, like: bool) {
        let Some(id) = item.video_id.as_deref() else { return };
        let db = self.db.lock();
        let r = if like {
            db.execute(
                "INSERT INTO likes(video_id,meta_json,liked_at) VALUES(?1,?2,?3)
                 ON CONFLICT(video_id) DO UPDATE SET meta_json=?2",
                params![id, serde_json::to_string(item).unwrap_or_default(), now() as i64],
            )
        } else {
            db.execute("DELETE FROM likes WHERE video_id=?1", params![id])
        };
        if let Err(e) = r {
            tracing::error!("like update failed: {e}");
        }
    }

    pub fn liked_ids(&self) -> Vec<String> {
        let db = self.db.lock();
        db.prepare("SELECT video_id FROM likes")
            .and_then(|mut s| s.query_map([], |r| r.get::<_, String>(0)).map(|rows| rows.flatten().collect()))
            .unwrap_or_default()
    }

    pub fn liked_items(&self) -> Vec<Item> {
        let db = self.db.lock();
        db.prepare("SELECT meta_json FROM likes ORDER BY liked_at DESC")
            .and_then(|mut s| s.query_map([], |r| r.get::<_, String>(0)).map(|rows| rows.flatten().collect::<Vec<_>>()))
            .unwrap_or_default()
            .iter()
            .filter_map(|j| serde_json::from_str::<Item>(j).ok())
            .collect()
    }

    /// Local likes with the time they were liked (for Smart cleanup).
    pub fn liked_with_time(&self) -> Vec<(Item, i64)> {
        let db = self.db.lock();
        db.prepare("SELECT meta_json, liked_at FROM likes")
            .and_then(|mut s| s.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))).map(|rows| rows.flatten().collect::<Vec<_>>()))
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(j, t)| Some((serde_json::from_str::<Item>(&j).ok()?, t)))
            .collect()
    }

    /// Stores/refreshes track metadata (so cached songs can be listed offline).
    pub fn upsert_meta(&self, item: &Item) {
        let Some(id) = item.video_id.as_deref() else { return };
        let artists = item.artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", ");
        let album = item.album.as_ref().map(|a| a.name.clone()).unwrap_or_default();
        let meta = serde_json::to_string(item).unwrap_or_default();
        let _ = self.db.lock().execute(
            "INSERT INTO tracks(video_id,title,artists,album,duration,thumbnail,meta_json,added,last_access)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?8)
             ON CONFLICT(video_id) DO UPDATE SET title=?2, artists=?3, album=?4, duration=COALESCE(?5,duration),
               thumbnail=COALESCE(?6,thumbnail), meta_json=?7, last_access=?8",
            params![id, item.title, artists, album, item.duration, item.thumbnail, meta, now() as i64],
        );
    }

    pub fn meta(&self, video_id: &str) -> Option<Item> {
        self.db
            .lock()
            .query_row("SELECT meta_json FROM tracks WHERE video_id=?1", [video_id], |r| r.get::<_, Option<String>>(0))
            .optional()
            .ok()
            .flatten()
            .flatten()
            .and_then(|s| serde_json::from_str(&s).ok())
    }

    /// Complete cached file for a track, if any (touches LRU timestamp).
    pub fn cached(&self, video_id: &str) -> Option<CachedFile> {
        let db = self.db.lock();
        let row: Option<(String, String, i64)> = db
            .query_row(
                "SELECT file, COALESCE(mime,'audio/webm'), size FROM tracks WHERE video_id=?1 AND complete=1 AND file IS NOT NULL",
                [video_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .ok()
            .flatten();
        let (file, mime, size) = row?;
        let path = PathBuf::from(file);
        if !path.exists() {
            let _ = db.execute("UPDATE tracks SET complete=0, file=NULL, size=0 WHERE video_id=?1", [video_id]);
            return None;
        }
        let _ = db.execute("UPDATE tracks SET last_access=?2, play_count=play_count+1 WHERE video_id=?1", params![video_id, now() as i64]);
        Some(CachedFile { path, mime, size: size.max(0) as u64 })
    }

    pub fn cached_ids(&self, ids: &[String]) -> Vec<String> {
        let db = self.db.lock();
        let Ok(mut stmt) = db.prepare("SELECT 1 FROM tracks WHERE video_id=?1 AND complete=1") else { return vec![] };
        ids.iter().filter(|id| stmt.exists([id.as_str()]).unwrap_or(false)).cloned().collect()
    }

    pub fn cached_items(&self) -> Vec<Item> {
        let db = self.db.lock();
        let Ok(mut stmt) = db.prepare("SELECT meta_json FROM tracks WHERE complete=1 ORDER BY last_access DESC") else { return vec![] };
        let rows = stmt.query_map([], |r| r.get::<_, Option<String>>(0));
        match rows {
            Ok(rows) => rows
                .flatten()
                .flatten()
                .filter_map(|s| serde_json::from_str::<Item>(&s).ok())
                .map(|mut i| {
                    i.cached = true;
                    i
                })
                .collect(),
            Err(_) => vec![],
        }
    }

    pub fn stats(&self) -> CacheStats {
        let db = self.db.lock();
        let (tracks, bytes): (i64, i64) = db
            .query_row("SELECT COUNT(*), COALESCE(SUM(size),0) FROM tracks WHERE complete=1", [], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap_or((0, 0));
        let stat = |k: &str| -> u64 {
            db.query_row("SELECT value FROM stats WHERE key=?1", [k], |r| r.get::<_, i64>(0)).unwrap_or(0).max(0) as u64
        };
        CacheStats {
            tracks: tracks.max(0) as u64,
            bytes: bytes.max(0) as u64,
            limit_bytes: self.settings.read().cache_limit_mb * 1024 * 1024,
            network_bytes: stat("network_bytes"),
            saved_bytes: stat("saved_bytes"),
        }
    }

    pub fn clear(&self) {
        let active: Vec<String> = self.active.lock().keys().cloned().collect();
        let db = self.db.lock();
        let files: Vec<(String, String)> = db
            .prepare("SELECT video_id, file FROM tracks WHERE complete=1 AND file IS NOT NULL")
            .and_then(|mut s| s.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).map(|rows| rows.flatten().collect()))
            .unwrap_or_default();
        for (id, f) in files {
            if active.contains(&id) {
                continue;
            }
            let _ = std::fs::remove_file(&f);
            let _ = db.execute("UPDATE tracks SET complete=0, file=NULL, size=0 WHERE video_id=?1", [id]);
        }
    }

    /// LRU eviction down to the configured size cap.
    fn evict(&self, keep: &str) {
        let limit = self.settings.read().cache_limit_mb * 1024 * 1024;
        let db = self.db.lock();
        let mut total: i64 = db.query_row("SELECT COALESCE(SUM(size),0) FROM tracks WHERE complete=1", [], |r| r.get(0)).unwrap_or(0);
        if (total as u64) <= limit {
            return;
        }
        let victims: Vec<(String, String, i64)> = db
            .prepare("SELECT video_id, file, size FROM tracks WHERE complete=1 AND file IS NOT NULL ORDER BY last_access ASC")
            .and_then(|mut s| s.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).map(|rows| rows.flatten().collect()))
            .unwrap_or_default();
        for (id, file, size) in victims {
            if (total as u64) <= limit {
                break;
            }
            if id == keep {
                continue;
            }
            let _ = std::fs::remove_file(&file);
            let _ = db.execute("UPDATE tracks SET complete=0, file=NULL, size=0 WHERE video_id=?1", [&id]);
            total -= size;
            tracing::info!("evicted {id} from cache ({size} bytes)");
        }
    }

    /// Returns the running (or a new) background download for a track.
    pub fn ensure_transfer(self: &Arc<Self>, video_id: &str) -> Arc<Transfer> {
        let mut active = self.active.lock();
        if let Some(t) = active.get(video_id) {
            if t.tx.borrow().error.is_none() {
                return t.clone();
            }
        }
        let (tx, _rx) = watch::channel(Progress::default());
        let t = Arc::new(Transfer {
            video_id: video_id.to_string(),
            path: paths::audio_cache_dir().join(format!("{video_id}.audio")),
            mime: RwLock::new("audio/webm".into()),
            tx,
        });
        active.insert(video_id.to_string(), t.clone());
        drop(active);
        let me = self.clone();
        let tt = t.clone();
        tauri::async_runtime::spawn(async move {
            let res = me.run_transfer(&tt).await;
            if let Err(e) = res {
                tracing::error!("download of {} failed: {e}", tt.video_id);
                let _ = std::fs::remove_file(&tt.path);
                tt.tx.send_modify(|p| p.error = Some(e.to_string()));
                if let Some(app) = me.app.get() {
                    let msg = e.to_string();
                    let unavailable = player::is_unavailable(&msg) || me.unavailable(&tt.video_id).is_some();
                    let _ = app.emit("playback-failed", serde_json::json!({ "videoId": tt.video_id, "message": msg, "unavailable": unavailable }));
                }
            }
            me.active.lock().remove(&tt.video_id);
        });
        t
    }

    async fn run_transfer(&self, t: &Transfer) -> Result<()> {
        let quality = self.settings.read().quality.clone();
        let id = t.video_id.as_str();
        let mut target = id.to_string();
        if let Some(r) = self.unavailable(id) {
            match self.kv_get(&format!("alt:{id}")).filter(|a| !a.is_empty()) {
                Some(a) => target = a,
                None => return Err(anyhow!("Not available in your region ({r})")),
            }
        } else if self.meta(id).is_some_and(|m| m.kind == "video") {
            // Prefer the audio-only song version of a music video: cleaner audio, fewer blocks (never wait long for it).
            if let Ok(Some(a)) = tokio::time::timeout(Duration::from_secs(3), self.counterpart(id)).await {
                tracing::info!("{id}: using song counterpart {a}");
                target = a;
            }
        }
        let t0 = std::time::Instant::now();
        let mut info = self.resolve_any(id, &mut target, &quality, true).await?;
        let resolved_ms = t0.elapsed().as_millis();
        let mut first_byte = true;
        let mut file = std::fs::OpenOptions::new().create(true).write(true).truncate(true).open(&t.path)?;
        *t.mime.write() = info.mime.clone();
        let mut pos: u64 = 0;
        let mut total: u64 = info.content_length.unwrap_or(0);
        if total > 0 {
            t.tx.send_modify(|p| p.total = total);
        }
        let mut fails = 0u32;
        let mut retried_ytdlp = false;
        let mut retried_alt = false;
        loop {
            if total > 0 && pos >= total {
                break;
            }
            let end = pos + CHUNK - 1;
            let end = if total > 0 { end.min(total - 1) } else { end };
            let url = info.url.clone();
            let headers = info.headers.clone();
            let build = |c: &reqwest::Client| {
                let mut rb = c.get(&url).header("Range", format!("bytes={pos}-{end}")).timeout(Duration::from_secs(60));
                for (k, v) in &headers {
                    rb = rb.header(k.as_str(), v.as_str());
                }
                rb
            };
            // Stream URLs are bound to the exit IP they were resolved through.
            let go = || async {
                match &info.via {
                    Some(p) => build(&self.net.client_for(p)).send().await.map_err(|e| anyhow!("Network error via {}: {e}", p.name)),
                    None => self.net.send(build).await,
                }
            };
            // First chunk: hedged (see `hedged_open`), so one stalled connection does not hold up playback.
            let res = if pos == 0 && first_byte {
                let (r, hedge_won) = hedged_open(go, Duration::from_millis(HEDGE_MS)).await;
                if hedge_won && r.is_ok() {
                    tracing::info!("{id}: hedged first chunk answered first");
                }
                r
            } else {
                match go().await {
                    Ok(r) => open_chunk(async { Ok(r) }, false).await,
                    Err(e) => Err(e),
                }
            };
            let resp = match res {
                Ok(r) if r.status.is_success() => r,
                Ok(r) => {
                    let st = r.status;
                    tracing::warn!("stream chunk HTTP {st} for {} (source {})", t.video_id, info.source);
                    if pos == 0 && !retried_ytdlp && info.source == "native" {
                        retried_ytdlp = true;
                        info = self.resolve_any(id, &mut target, &quality, false).await?;
                        *t.mime.write() = info.mime.clone();
                        total = info.content_length.unwrap_or(0);
                        continue;
                    }
                    if pos == 0 && !retried_alt && target == id {
                        retried_alt = true;
                        if let Some(alt) = self.find_alt(id).await {
                            tracing::info!("{id}: stream refused, trying song counterpart {alt}");
                            target = alt;
                            info = player::resolve(&self.net, &target, &quality, true).await?;
                            *t.mime.write() = info.mime.clone();
                            total = info.content_length.unwrap_or(0);
                            retried_ytdlp = info.source != "native";
                            continue;
                        }
                    }
                    fails += 1;
                    if fails > 3 {
                        return Err(anyhow!("audio server returned HTTP {st}"));
                    }
                    continue;
                }
                Err(e) => {
                    fails += 1;
                    if fails > 3 {
                        return Err(e);
                    }
                    tokio::time::sleep(Duration::from_millis(500 * u64::from(fails))).await;
                    continue;
                }
            };
            if total == 0 {
                // "Content-Range: bytes 0-123/4567"
                total = resp.range_total.or_else(|| if resp.status.as_u16() == 200 { resp.len } else { None }).unwrap_or(0);
                if total == 0 {
                    return Err(anyhow!("unknown stream size"));
                }
                t.tx.send_modify(|p| p.total = total);
            }
            let full_body = resp.status.as_u16() == 200;
            let Opened { mut stream, first, .. } = resp;
            let mut first = first.map(Ok);
            let mut chunk_ok = true;
            loop {
                let b = match first.take() {
                    Some(b) => b,
                    None => match stream.next().await {
                        Some(b) => b,
                        None => break,
                    },
                };
                match b {
                    Ok(bytes) => {
                        if first_byte {
                            first_byte = false;
                            tracing::info!("ttfb {id}: first audio byte after {} ms (URL in {resolved_ms} ms, {})", t0.elapsed().as_millis(), info.source);
                        }
                        file.seek(SeekFrom::Start(pos))?;
                        file.write_all(&bytes)?;
                        pos += bytes.len() as u64;
                        let p = pos;
                        t.tx.send_modify(|pr| pr.written = p);
                    }
                    Err(e) => {
                        tracing::warn!("chunk interrupted at {pos}: {e}");
                        chunk_ok = false;
                        break;
                    }
                }
            }
            if !chunk_ok {
                fails += 1;
                if fails > 5 {
                    return Err(anyhow!("download kept failing"));
                }
                continue;
            }
            fails = 0;
            if full_body {
                break;
            }
        }
        file.flush()?;
        drop(file);
        let size = pos;
        {
            let db = self.db.lock();
            db.execute(
                "INSERT INTO tracks(video_id, added, last_access) VALUES(?1, ?2, ?2) ON CONFLICT(video_id) DO NOTHING",
                params![t.video_id, now() as i64],
            )?;
            db.execute(
                "UPDATE tracks SET file=?2, mime=?3, itag=?4, size=?5, complete=1, last_access=?6 WHERE video_id=?1",
                params![t.video_id, t.path.to_string_lossy(), info.mime, info.itag, size as i64, now() as i64],
            )?;
        }
        self.add_stat("network_bytes", size);
        t.tx.send_modify(|p| {
            p.total = size;
            p.done = true;
        });
        tracing::info!("cached {} ({} KB, itag {})", t.video_id, size / 1024, info.itag);
        if let Some(app) = self.app.get() {
            let _ = app.emit("track-cached", t.video_id.clone());
        }
        self.evict(&t.video_id);
        Ok(())
    }

    /// Ensures a track is fully cached and returns its file (used by downloads).
    pub async fn ensure_complete<F: Fn(f64)>(self: &Arc<Self>, video_id: &str, on_progress: F) -> Result<CachedFile> {
        if let Some(c) = self.cached(video_id) {
            return Ok(c);
        }
        let t = self.ensure_transfer(video_id);
        let mut rx = t.tx.subscribe();
        loop {
            let p = rx.borrow().clone();
            if let Some(e) = p.error {
                return Err(anyhow!(e));
            }
            if p.done {
                break;
            }
            if p.total > 0 {
                on_progress(p.written as f64 / p.total as f64);
            }
            if rx.changed().await.is_err() {
                break;
            }
        }
        self.cached(video_id).ok_or_else(|| anyhow!("track was not cached"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// Local server: the first connection stalls for `stall_ms` before answering, later ones answer at once.
    async fn server(stall_ms: u64) -> (String, Arc<std::sync::atomic::AtomicUsize>) {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        let n = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let n2 = n.clone();
        tokio::spawn(async move {
            loop {
                let Ok((mut s, _)) = l.accept().await else { break };
                let k = n2.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                tokio::spawn(async move {
                    let mut buf = [0u8; 2048];
                    let _ = s.read(&mut buf).await;
                    if k == 0 {
                        tokio::time::sleep(Duration::from_millis(stall_ms)).await;
                    }
                    let body = if k == 0 { "slow" } else { "fast" };
                    let resp = format!("HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 0-3/100\r\nContent-Length: 4\r\nConnection: close\r\n\r\n{body}");
                    let _ = s.write_all(resp.as_bytes()).await;
                });
            }
        });
        (format!("http://{addr}/a"), n)
    }

    fn client() -> reqwest::Client {
        reqwest::Client::builder().no_proxy().build().unwrap()
    }

    #[tokio::test]
    async fn hedge_wins_when_first_connection_stalls() {
        let (url, n) = server(3000).await;
        let cl = client();
        let t = std::time::Instant::now();
        let go = || async { cl.get(&url).send().await.map_err(anyhow::Error::from) };
        let (r, hedge_won) = hedged_open(go, Duration::from_millis(200)).await;
        let o = r.unwrap();
        assert!(hedge_won, "the duplicate request should answer first");
        assert_eq!(o.first.as_deref(), Some(&b"fast"[..]));
        assert_eq!(o.range_total, Some(100));
        assert!(t.elapsed() < Duration::from_millis(2000), "took {:?}", t.elapsed());
        assert_eq!(n.load(std::sync::atomic::Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn no_hedge_when_server_is_quick() {
        let (url, n) = server(0).await;
        let cl = client();
        let go = || async { cl.get(&url).send().await.map_err(anyhow::Error::from) };
        let (r, hedge_won) = hedged_open(go, Duration::from_millis(800)).await;
        assert!(!hedge_won);
        assert_eq!(r.unwrap().first.as_deref(), Some(&b"slow"[..]));
        assert_eq!(n.load(std::sync::atomic::Ordering::SeqCst), 1, "the backup must not be sent");
    }

    #[tokio::test]
    async fn hedge_covers_a_failed_first_request() {
        let (url, _) = server(0).await;
        let cl = client();
        let calls = std::sync::atomic::AtomicUsize::new(0);
        let go = || {
            let k = calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let (cl, url) = (cl.clone(), url.clone());
            async move {
                if k == 0 {
                    Err(anyhow!("connection reset"))
                } else {
                    cl.get(&url).send().await.map_err(anyhow::Error::from)
                }
            }
        };
        let (r, hedge_won) = hedged_open(go, Duration::from_millis(100)).await;
        assert!(hedge_won);
        assert!(r.is_ok());
    }

    /// Real network: resolve + first audio byte for a few tracks through the configured lanes.
    /// Run: cargo test --bin nava ttfb_live -- --ignored --nocapture
    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn ttfb_live() {
        let settings = Arc::new(RwLock::new(Settings::load()));
        let net = Net::new(settings.clone());
        let q = settings.read().quality.clone();
        let ids: Vec<String> = std::env::var("NAVA_TTFB_IDS").unwrap_or_else(|_| "fJ9rUzIMcZQ,hTWKbfoikeg,JGwWNGJdvx8,kJQP7kiw5Fk".into()).split(',').map(String::from).collect();
        // Warm the worker the way the app does at startup.
        let _ = crate::ytworker::extract(net.proxy_url().as_deref(), player::PROBE_ID, "250/251/bestaudio", None, None).await;
        for id in &ids {
            let t = std::time::Instant::now();
            let s = match player::resolve(&net, id, &q, true).await {
                Ok(s) => s,
                Err(e) => {
                    println!("{id}: resolve failed after {} ms: {e}", t.elapsed().as_millis());
                    continue;
                }
            };
            let url_ms = t.elapsed().as_millis();
            let s2 = s.clone();
            let build = move |c: &reqwest::Client| {
                let mut rb = c.get(&s2.url).header("Range", format!("bytes=0-{}", CHUNK - 1)).timeout(Duration::from_secs(60));
                for (k, v) in &s2.headers {
                    rb = rb.header(k.as_str(), v.as_str());
                }
                rb
            };
            let go = || async {
                match &s.via {
                    Some(p) => build(&net.client_for(p)).send().await.map_err(anyhow::Error::from),
                    None => net.send(&build).await,
                }
            };
            let (r, hedged) = hedged_open(go, Duration::from_millis(HEDGE_MS)).await;
            match r {
                Ok(o) => println!("TTFB {id}: {} ms (URL {url_ms} ms, {} via {:?}, HTTP {}, hedge won {hedged})", t.elapsed().as_millis(), s.source, s.via.as_ref().map(|p| p.name.clone()), o.status),
                Err(e) => println!("{id}: first chunk failed: {e}"),
            }
        }
    }
}
