//! Local music library: folders scanned into SQLite (tags + embedded cover via lofty), and
//! local playlists that mix YouTube tracks and local files in any order. Local playlists are
//! never pushed to YouTube.
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use anyhow::{anyhow, Result};
use parking_lot::Mutex;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::auth::now;
use crate::innertube::{Collection, Item, Ref};
use crate::paths;

pub const EXTS: &[&str] = &["mp3", "m4a", "opus", "ogg", "flac", "wav"];
pub const PREFIX: &str = "local:";
pub const ART_PREFIX: &str = "local-art:";

/// True for every id that is not a YouTube video id (local files and personal-server tracks).
pub fn is_local(id: &str) -> bool {
    id.starts_with(PREFIX) || id.starts_with(crate::subsonic::PREFIX) || id.starts_with(crate::radio::PREFIX)
}

pub fn mime_for(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref() {
        Some("mp3") => "audio/mpeg",
        Some("m4a") => "audio/mp4",
        Some("opus") | Some("ogg") => "audio/ogg",
        Some("flac") => "audio/flac",
        Some("wav") => "audio/wav",
        _ => "application/octet-stream",
    }
}

fn hash_path(p: &Path) -> String {
    let s = p.to_string_lossy().to_lowercase();
    hex::encode(&Sha256::digest(s.as_bytes())[..8])
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ScanResult {
    pub total: usize,
    pub added: usize,
    pub removed: usize,
    pub folders: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistInfo {
    pub id: String,
    pub name: String,
    pub count: usize,
    pub yt_id: Option<String>,
    pub thumbnail: Option<String>,
    /// Smart-playlist rule (most, recent, offline, repeat, persian); None = manual.
    pub smart: Option<String>,
    /// Up to 4 distinct cover thumbnails (stacked-cover cards).
    #[serde(default)]
    pub covers: Vec<String>,
}

/// Up to 4 distinct thumbnails from a track list.
pub fn covers_of(items: &[Item]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for t in items.iter().filter_map(|i| i.thumbnail.as_ref()) {
        if !out.contains(t) {
            out.push(t.clone());
            if out.len() == 4 {
                break;
            }
        }
    }
    out
}

pub struct Library {
    pub(crate) db: Mutex<Connection>,
    scanning: Mutex<()>,
}

struct Row {
    hex: String,
    path: String,
    title: String,
    artist: String,
    album: String,
    duration: Option<u32>,
    has_art: bool,
}

fn row_item(r: &Row) -> Item {
    Item {
        kind: "local".into(),
        title: r.title.clone(),
        subtitle: r.artist.clone(),
        video_id: Some(format!("{PREFIX}{}", r.hex)),
        browse_id: None,
        playlist_id: None,
        artists: if r.artist.is_empty() { vec![] } else { vec![Ref { name: r.artist.clone(), id: None }] },
        album: if r.album.is_empty() { None } else { Some(Ref { name: r.album.clone(), id: None }) },
        duration: r.duration,
        thumbnail: if r.has_art { Some(format!("{ART_PREFIX}{}", r.hex)) } else { None },
        cached: true,
    }
}

const COLS: &str = "hex, path, title, artist, album, duration, has_art";

fn map_row(r: &rusqlite::Row) -> rusqlite::Result<Row> {
    Ok(Row {
        hex: r.get(0)?,
        path: r.get(1)?,
        title: r.get(2)?,
        artist: r.get(3)?,
        album: r.get(4)?,
        duration: r.get::<_, Option<i64>>(5)?.map(|d| d as u32),
        has_art: r.get::<_, i64>(6)? != 0,
    })
}

/// Reads tags with lofty; falls back to the file name.
fn read_tags(path: &Path) -> (String, String, String, Option<u32>, bool) {
    use lofty::file::{AudioFile, TaggedFileExt};
    use lofty::tag::Accessor;
    let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let Ok(f) = lofty::read_from_path(path) else { return (stem, String::new(), String::new(), None, false) };
    let dur = f.properties().duration().as_secs() as u32;
    let tag = f.primary_tag().or_else(|| f.first_tag());
    let (mut title, mut artist, mut album, mut art) = (String::new(), String::new(), String::new(), false);
    if let Some(t) = tag {
        title = t.title().map(|s| s.trim().to_string()).unwrap_or_default();
        artist = t.artist().map(|s| s.trim().to_string()).unwrap_or_default();
        album = t.album().map(|s| s.trim().to_string()).unwrap_or_default();
        art = !t.pictures().is_empty();
    }
    if title.is_empty() {
        // "Artist - Title" file names are common.
        match stem.split_once(" - ") {
            Some((a, t)) if artist.is_empty() => {
                artist = a.trim().into();
                title = t.trim().into();
            }
            _ => title = stem,
        }
    }
    (title, artist, album, (dur > 0).then_some(dur), art)
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    if depth > 12 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_symlink() {
            continue;
        }
        if ft.is_dir() {
            walk(&p, out, depth + 1);
        } else if p.extension().and_then(|x| x.to_str()).is_some_and(|x| EXTS.contains(&x.to_ascii_lowercase().as_str())) {
            out.push(p);
        }
    }
}

impl Library {
    pub fn open() -> Result<Self> {
        Self::with_conn(Connection::open(paths::db_path())?)
    }

    /// In-memory library for tests (same schema, nothing touches the user's database).
    #[cfg(test)]
    pub fn open_memory() -> Result<Self> {
        Self::with_conn(Connection::open_in_memory()?)
    }

    fn with_conn(conn: Connection) -> Result<Self> {
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS local_tracks (
                hex TEXT PRIMARY KEY, path TEXT NOT NULL UNIQUE, mtime INTEGER NOT NULL, size INTEGER NOT NULL,
                title TEXT NOT NULL, artist TEXT NOT NULL, album TEXT NOT NULL, duration INTEGER, has_art INTEGER NOT NULL,
                gen INTEGER NOT NULL DEFAULT 0);
             CREATE TABLE IF NOT EXISTS local_playlists (
                id TEXT PRIMARY KEY, name TEXT NOT NULL, yt_id TEXT, items_json TEXT NOT NULL DEFAULT '[]',
                created INTEGER NOT NULL, updated INTEGER NOT NULL);",
        )?;
        let _ = conn.execute("ALTER TABLE local_playlists ADD COLUMN smart TEXT", []);
        crate::history::init_schema(&conn)?;
        let lib = Self { db: Mutex::new(conn), scanning: Mutex::new(()) };
        lib.ensure_default_playlists();
        Ok(lib)
    }

    /// Incremental scan: unchanged files (same mtime + size) are skipped; vanished files are dropped.
    pub fn scan(&self, folders: &[String]) -> ScanResult {
        let _g = self.scanning.lock();
        let gen = now() as i64;
        let mut files = vec![];
        let mut nfold = 0;
        for f in folders {
            let p = PathBuf::from(f);
            if p.is_dir() {
                nfold += 1;
                walk(&p, &mut files, 0);
            }
        }
        let mut res = ScanResult { folders: nfold, ..Default::default() };
        for p in &files {
            let Ok(md) = std::fs::metadata(p) else { continue };
            let size = md.len() as i64;
            let mtime = md.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0);
            let hex = hash_path(p);
            let path = p.to_string_lossy().to_string();
            let same = {
                let db = self.db.lock();
                db.query_row("SELECT mtime, size FROM local_tracks WHERE hex=?1", params![hex], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))
                    .optional()
                    .ok()
                    .flatten()
                    == Some((mtime, size))
            };
            if same {
                let _ = self.db.lock().execute("UPDATE local_tracks SET gen=?1 WHERE hex=?2", params![gen, hex]);
                continue;
            }
            let (title, artist, album, dur, art) = read_tags(p);
            let _ = self.db.lock().execute(
                "INSERT INTO local_tracks(hex,path,mtime,size,title,artist,album,duration,has_art,gen) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)
                 ON CONFLICT(hex) DO UPDATE SET path=?2, mtime=?3, size=?4, title=?5, artist=?6, album=?7, duration=?8, has_art=?9, gen=?10",
                params![hex, path, mtime, size, title, artist, album, dur.map(|d| d as i64), art as i64, gen],
            );
            res.added += 1;
        }
        res.removed = self.db.lock().execute("DELETE FROM local_tracks WHERE gen<>?1", params![gen]).unwrap_or(0);
        res.total = files.len();
        tracing::info!("local library scan: {} files in {} folders ({} new/changed, {} removed)", res.total, res.folders, res.added, res.removed);
        res
    }

    pub fn tracks(&self, query: Option<&str>, limit: usize) -> Vec<Item> {
        let db = self.db.lock();
        let q = query.map(str::trim).unwrap_or("");
        let rows: Vec<Row> = if q.is_empty() {
            let Ok(mut s) = db.prepare(&format!("SELECT {COLS} FROM local_tracks ORDER BY artist COLLATE NOCASE, album COLLATE NOCASE, title COLLATE NOCASE LIMIT ?1")) else { return vec![] };
            s.query_map(params![limit as i64], map_row).map(|it| it.flatten().collect()).unwrap_or_default()
        } else {
            let like = format!("%{}%", q.replace('%', "").replace('_', ""));
            let Ok(mut s) = db.prepare(&format!(
                "SELECT {COLS} FROM local_tracks WHERE title LIKE ?1 OR artist LIKE ?1 OR album LIKE ?1 OR path LIKE ?1
                 ORDER BY title COLLATE NOCASE LIMIT ?2"
            )) else {
                return vec![];
            };
            s.query_map(params![like, limit as i64], map_row).map(|it| it.flatten().collect()).unwrap_or_default()
        };
        rows.iter().map(row_item).collect()
    }

    /// Local tracks inside a folder (used for the "Downloaded" view), newest first.
    pub fn tracks_under(&self, dir: &str) -> Vec<Item> {
        let mut d = dir.trim_end_matches(['\\', '/']).to_string();
        d.push('\\');
        let db = self.db.lock();
        let Ok(mut s) = db.prepare(&format!("SELECT {COLS} FROM local_tracks WHERE lower(path) LIKE lower(?1) ESCAPE '!' ORDER BY mtime DESC LIMIT 5000")) else { return vec![] };
        let like = format!("{}%", d.replace('!', "!!").replace('%', "!%").replace('_', "!_"));
        s.query_map(params![like], map_row).map(|it| it.flatten().map(|r| row_item(&r)).collect()).unwrap_or_default()
    }

    /// Path of the newest local file whose title/artist match (downloaded copy of a YouTube track).
    pub fn find_file(&self, title: &str, artist: &str) -> Option<PathBuf> {
        self.db
            .lock()
            .query_row(
                "SELECT path FROM local_tracks WHERE title=?1 COLLATE NOCASE AND (artist=?2 COLLATE NOCASE OR ?2='') ORDER BY mtime DESC LIMIT 1",
                params![title, artist],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .ok()
            .flatten()
            .map(PathBuf::from)
    }

    pub fn count(&self) -> usize {
        self.db.lock().query_row("SELECT COUNT(*) FROM local_tracks", [], |r| r.get::<_, i64>(0)).unwrap_or(0) as usize
    }

    fn row(&self, hex: &str) -> Option<Row> {
        self.db.lock().query_row(&format!("SELECT {COLS} FROM local_tracks WHERE hex=?1"), params![hex], map_row).optional().ok().flatten()
    }

    /// Path of a local track by its id hex (only paths that were scanned are ever served).
    pub fn path(&self, hex: &str) -> Option<PathBuf> {
        self.row(hex).map(|r| PathBuf::from(r.path))
    }

    pub fn item(&self, hex: &str) -> Option<Item> {
        self.row(hex).map(|r| row_item(&r))
    }

    /// Embedded cover art (bytes, mime).
    pub fn art(&self, hex: &str) -> Option<(Vec<u8>, String)> {
        use lofty::file::TaggedFileExt;
        let p = self.path(hex)?;
        let f = lofty::read_from_path(&p).ok()?;
        let tag = f.primary_tag().or_else(|| f.first_tag())?;
        let pic = tag.pictures().first()?;
        let mime = pic.mime_type().map(|m| m.as_str().to_string()).unwrap_or_else(|| crate::server::sniff_mime(pic.data()).to_string());
        Some((pic.data().to_vec(), mime))
    }

    // ------------------------------------------------------------ playlists

    pub(crate) fn load_items(&self, id: &str) -> Result<(String, Option<String>, Vec<Item>)> {
        let (name, yt, json): (String, Option<String>, String) = self
            .db
            .lock()
            .query_row("SELECT name, yt_id, items_json FROM local_playlists WHERE id=?1", params![id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .optional()?
            .ok_or_else(|| anyhow!("Playlist not found"))?;
        Ok((name, yt, serde_json::from_str(&json).unwrap_or_default()))
    }

    pub(crate) fn save_items(&self, id: &str, items: &[Item]) -> Result<()> {
        self.db.lock().execute(
            "UPDATE local_playlists SET items_json=?1, updated=?2 WHERE id=?3",
            params![serde_json::to_string(items)?, now() as i64, id],
        )?;
        Ok(())
    }

    pub fn playlists(&self) -> Vec<PlaylistInfo> {
        let db = self.db.lock();
        let Ok(mut s) = db.prepare("SELECT id, name, yt_id, items_json, smart FROM local_playlists ORDER BY (smart IS NULL), created, updated DESC") else { return vec![] };
        s.query_map([], |r| {
            let items: Vec<Item> = serde_json::from_str(&r.get::<_, String>(3)?).unwrap_or_default();
            Ok(PlaylistInfo {
                id: r.get(0)?,
                name: r.get(1)?,
                yt_id: r.get(2)?,
                count: items.len(),
                thumbnail: items.iter().find_map(|i| i.thumbnail.clone()),
                covers: covers_of(&items),
                smart: r.get(4)?,
            })
        })
        .map(|it| it.flatten().collect())
        .unwrap_or_default()
    }

    pub fn create(&self, name: &str, yt_id: Option<String>, items: Vec<Item>) -> Result<PlaylistInfo> {
        let name = name.trim();
        if name.is_empty() {
            return Err(anyhow!("Give the playlist a name"));
        }
        let id = format!("{:016x}", rand::random::<u64>());
        let items: Vec<Item> = items.into_iter().filter(|i| i.video_id.is_some()).collect();
        self.db.lock().execute(
            "INSERT INTO local_playlists(id,name,yt_id,items_json,created,updated) VALUES(?1,?2,?3,?4,?5,?5)",
            params![id, name, yt_id, serde_json::to_string(&items)?, now() as i64],
        )?;
        Ok(PlaylistInfo { id, name: name.into(), count: items.len(), yt_id, thumbnail: items.iter().find_map(|i| i.thumbnail.clone()), covers: covers_of(&items), smart: None })
    }

    pub fn rename(&self, id: &str, name: &str) -> Result<()> {
        if name.trim().is_empty() {
            return Err(anyhow!("Give the playlist a name"));
        }
        self.db.lock().execute("UPDATE local_playlists SET name=?1, updated=?2 WHERE id=?3", params![name.trim(), now() as i64, id])?;
        Ok(())
    }

    pub fn delete(&self, id: &str) -> Result<()> {
        self.db.lock().execute("DELETE FROM local_playlists WHERE id=?1", params![id])?;
        Ok(())
    }

    pub fn add(&self, id: &str, items: Vec<Item>) -> Result<usize> {
        if self.smart_rule(id).is_some() {
            return Err(anyhow!("This is a smart playlist - it fills itself. Add the song to a normal playlist instead."));
        }
        let (_, _, mut cur) = self.load_items(id)?;
        for i in &items {
            self.remember(i, true);
        }
        let add: Vec<Item> = items.into_iter().filter(|i| i.video_id.is_some()).map(|mut i| { i.cached = false; i }).collect();
        let n = add.len();
        cur.extend(add);
        self.save_items(id, &cur)?;
        Ok(n)
    }

    pub fn remove(&self, id: &str, index: usize) -> Result<()> {
        if self.smart_rule(id).is_some() {
            return Err(anyhow!("Smart playlists update themselves; songs cannot be removed by hand."));
        }
        let (_, _, mut cur) = self.load_items(id)?;
        if index < cur.len() {
            cur.remove(index);
        }
        self.save_items(id, &cur)
    }

    pub fn move_item(&self, id: &str, from: usize, to: usize) -> Result<()> {
        if self.smart_rule(id).is_some() {
            return Err(anyhow!("Smart playlists are sorted automatically."));
        }
        let (_, _, mut cur) = self.load_items(id)?;
        if from < cur.len() {
            let it = cur.remove(from);
            cur.insert(to.min(cur.len()), it);
        }
        self.save_items(id, &cur)
    }

    /// Playlist as a Collection; local entries are refreshed from the library (tags may change).
    pub fn get(&self, id: &str) -> Result<Collection> {
        let (name, yt, items) = self.load_items(id)?;
        let tracks: Vec<Item> = items
            .into_iter()
            .map(|i| match i.video_id.as_deref().and_then(|v| v.strip_prefix(PREFIX)) {
                Some(hex) => self.item(hex).unwrap_or(i),
                None => i,
            })
            .collect();
        let locals = tracks.iter().filter(|t| t.kind == "local").count();
        let mut sub = format!("{} tracks", tracks.len());
        if locals > 0 {
            sub.push_str(&format!(" - {locals} local"));
        }
        Ok(Collection {
            id: id.into(),
            kind: "localPlaylist".into(),
            title: name,
            subtitle: sub,
            second_subtitle: if yt.is_some() { "Copied from a YouTube playlist; local files stay on this PC only".into() } else { "Local playlist (this PC only)".into() },
            description: String::new(),
            thumbnail: tracks.iter().find_map(|t| t.thumbnail.clone()),
            playlist_id: yt,
            tracks,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_ids() {
        assert!(is_local("local:0123456789abcdef"));
        assert!(!is_local("dQw4w9WgXcQ"));
        assert_eq!(mime_for(Path::new("a.FLAC")), "audio/flac");
        assert_eq!(hash_path(Path::new("C:\\A.mp3")), hash_path(Path::new("c:\\a.MP3")));
    }
}
