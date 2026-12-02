//! Backup export / import as one .zip file.
//!
//! Parts (any mix, or all): settings, favorites (+ keep + styles), playlists, history, liked, disliked,
//! radio (favourite stations) and files (the downloaded songs folder; can be large).
//! Layout: `manifest.json`, `settings.json`, `radio_favorites.json`, `db/<table>.json` (rows as JSON objects),
//! `files/<path inside the download folder>`. No secrets: keys, tokens, cookies and server passwords live in
//! Windows Credential Manager and are never exported.
use std::collections::HashSet;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{anyhow, Context, Result};
use base64::Engine;
use rusqlite::types::ValueRef;
use rusqlite::Connection;
use serde::Serialize;
use serde_json::{json, Map, Value};
use tauri::{AppHandle, Manager, State};

use crate::paths;
use crate::state::AppState;

type S<'a> = State<'a, Arc<AppState>>;

pub const PARTS: &[&str] = &["settings", "favorites", "playlists", "history", "liked", "disliked", "radio", "files"];

fn tables_of(part: &str) -> &'static [&'static str] {
    match part {
        "favorites" => &["favorites", "keep_tracks", "track_genre"],
        "playlists" => &["local_playlists"],
        "history" => &["play_history"],
        "liked" => &["likes"],
        "disliked" => &["blocked"],
        _ => &[],
    }
}

/// Track metadata goes with every part that stores bare track ids.
fn needs_meta(parts: &HashSet<String>) -> bool {
    ["favorites", "playlists", "history", "disliked"].iter().any(|p| parts.contains(*p))
}

pub fn default_dir() -> PathBuf {
    dirs::document_dir().or_else(dirs::home_dir).unwrap_or_else(std::env::temp_dir).join("Nava Backups")
}

fn backup_dir(st: &AppState) -> PathBuf {
    let d = st.settings.read().backup.dir.trim().to_string();
    if d.is_empty() {
        default_dir()
    } else {
        PathBuf::from(d)
    }
}

fn now_secs() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn open_db() -> Result<Connection> {
    let c = Connection::open(paths::db_path())?;
    c.busy_timeout(std::time::Duration::from_secs(10))?;
    Ok(c)
}

fn table_exists(c: &Connection, t: &str) -> bool {
    c.query_row("SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1", [t], |_| Ok(())).is_ok()
}

fn columns(c: &Connection, t: &str) -> Result<Vec<String>> {
    let mut s = c.prepare(&format!("PRAGMA table_info(\"{t}\")"))?;
    let v = s.query_map([], |r| r.get::<_, String>(1))?.filter_map(|x| x.ok()).collect();
    Ok(v)
}

fn dump(c: &Connection, t: &str) -> Result<Vec<Value>> {
    if !table_exists(c, t) {
        return Ok(vec![]);
    }
    let cols = columns(c, t)?;
    let mut s = c.prepare(&format!("SELECT * FROM \"{t}\""))?;
    let rows = s.query_map([], |r| {
        let mut m = Map::new();
        for (i, name) in cols.iter().enumerate() {
            let v = match r.get_ref(i)? {
                ValueRef::Null => Value::Null,
                ValueRef::Integer(n) => json!(n),
                ValueRef::Real(f) => json!(f),
                ValueRef::Text(b) => json!(String::from_utf8_lossy(b)),
                ValueRef::Blob(b) => json!({ "$b64": base64::engine::general_purpose::STANDARD.encode(b) }),
            };
            m.insert(name.clone(), v);
        }
        Ok(Value::Object(m))
    })?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

fn to_sql(v: &Value) -> rusqlite::types::Value {
    use rusqlite::types::Value as V;
    match v {
        Value::Null => V::Null,
        Value::Bool(b) => V::Integer(*b as i64),
        Value::Number(n) => n.as_i64().map(V::Integer).or_else(|| n.as_f64().map(V::Real)).unwrap_or(V::Null),
        Value::String(s) => V::Text(s.clone()),
        Value::Object(o) => match o.get("$b64").and_then(Value::as_str) {
            Some(b) => V::Blob(base64::engine::general_purpose::STANDARD.decode(b).unwrap_or_default()),
            None => V::Text(v.to_string()),
        },
        Value::Array(_) => V::Text(v.to_string()),
    }
}

/// Writes rows into a table. Only columns that exist here are used (older/newer backups still load).
/// merge: existing rows win (history rows are added unless the same play is already there);
/// replace: the table is emptied first.
fn restore(c: &mut Connection, t: &str, rows: &[Value], replace: bool) -> Result<usize> {
    if !table_exists(c, t) {
        return Ok(0);
    }
    let have: Vec<String> = columns(c, t)?;
    let tx = c.transaction()?;
    if replace {
        tx.execute(&format!("DELETE FROM \"{t}\""), [])?;
    }
    let mut n = 0;
    for row in rows {
        let Some(o) = row.as_object() else { continue };
        let mut cols: Vec<&String> = have.iter().filter(|k| o.contains_key(k.as_str())).collect();
        if t == "play_history" {
            // autoincrement id differs between PCs: let SQLite assign it
            cols.retain(|k| k.as_str() != "id");
            if !replace {
                let tid = o.get("track_id").and_then(Value::as_str).unwrap_or("");
                let started = o.get("started").and_then(Value::as_i64).unwrap_or(0);
                let dup = tx.query_row("SELECT 1 FROM play_history WHERE track_id=?1 AND started=?2", rusqlite::params![tid, started], |_| Ok(())).is_ok();
                if dup {
                    continue;
                }
            }
        }
        if cols.is_empty() {
            continue;
        }
        let names: Vec<String> = cols.iter().map(|k| format!("\"{k}\"")).collect();
        let marks: Vec<String> = (1..=cols.len()).map(|i| format!("?{i}")).collect();
        let verb = if replace { "INSERT OR REPLACE" } else { "INSERT OR IGNORE" };
        let sql = format!("{verb} INTO \"{t}\" ({}) VALUES ({})", names.join(","), marks.join(","));
        let vals: Vec<rusqlite::types::Value> = cols.iter().map(|k| to_sql(&o[k.as_str()])).collect();
        n += tx.execute(&sql, rusqlite::params_from_iter(vals.iter()))?;
    }
    tx.commit()?;
    Ok(n)
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        match e.file_type() {
            Ok(ft) if ft.is_dir() => walk(&p, out),
            Ok(ft) if ft.is_file() => out.push(p),
            _ => {}
        }
    }
}

// ---------------------------------------------------------------- export

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct BackupResult {
    pub path: String,
    pub bytes: u64,
    pub parts: Vec<String>,
    /// Rows (or files) per part.
    pub counts: Map<String, Value>,
}

fn export(st: &AppState, parts: &HashSet<String>, path: &Path) -> Result<BackupResult> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension("zip.part");
    let file = std::fs::File::create(&tmp).with_context(|| format!("cannot write {}", tmp.display()))?;
    let mut z = zip::ZipWriter::new(file);
    let deflate = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let stored = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored).large_file(true);
    let mut counts = Map::new();

    if parts.contains("settings") {
        let s = st.settings.read().clone();
        z.start_file("settings.json", deflate)?;
        z.write_all(serde_json::to_string_pretty(&s)?.as_bytes())?;
        counts.insert("settings".into(), json!(1));
    }
    if parts.contains("radio") {
        let favs = crate::radio::radio_favorites();
        z.start_file("radio_favorites.json", deflate)?;
        z.write_all(serde_json::to_string(&favs)?.as_bytes())?;
        counts.insert("radio".into(), json!(favs.len()));
    }
    let db = open_db()?;
    let mut tables: Vec<&str> = parts.iter().flat_map(|p| tables_of(p).iter().copied()).collect();
    if needs_meta(parts) {
        tables.push("track_meta");
    }
    for p in parts.iter().filter(|p| !tables_of(p).is_empty()) {
        let mut n = 0;
        for t in tables_of(p) {
            let rows = dump(&db, t)?;
            if *t == tables_of(p)[0] {
                n = rows.len();
            }
            z.start_file(format!("db/{t}.json"), deflate)?;
            z.write_all(serde_json::to_vec(&rows)?.as_slice())?;
        }
        counts.insert(p.clone(), json!(n));
    }
    if needs_meta(parts) {
        let rows = dump(&db, "track_meta")?;
        z.start_file("db/track_meta.json", deflate)?;
        z.write_all(serde_json::to_vec(&rows)?.as_slice())?;
    }
    drop(db);

    if parts.contains("files") {
        let root = PathBuf::from(st.settings.read().download_dir.clone());
        let mut files = vec![];
        walk(&root, &mut files);
        let mut n = 0;
        for f in files {
            let Ok(rel) = f.strip_prefix(&root) else { continue };
            let name = format!("files/{}", rel.to_string_lossy().replace('\\', "/"));
            let Ok(mut src) = std::fs::File::open(&f) else { continue };
            z.start_file(name, stored)?;
            std::io::copy(&mut src, &mut z)?;
            n += 1;
        }
        counts.insert("files".into(), json!(n));
    }

    let mut list: Vec<String> = parts.iter().cloned().collect();
    list.sort_by_key(|p| PARTS.iter().position(|x| x == p).unwrap_or(99));
    let manifest = json!({ "app": "nava", "format": 1, "version": env!("CARGO_PKG_VERSION"), "created": now_secs(), "parts": list, "counts": counts });
    z.start_file("manifest.json", deflate)?;
    z.write_all(serde_json::to_string_pretty(&manifest)?.as_bytes())?;
    z.finish()?;
    std::fs::rename(&tmp, path)?;
    let bytes = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    tracing::info!("backup exported to {} ({} bytes, parts {:?})", path.display(), bytes, list);
    Ok(BackupResult { path: path.to_string_lossy().into_owned(), bytes, parts: list, counts })
}

fn clean_parts(parts: Vec<String>) -> HashSet<String> {
    let all = parts.iter().any(|p| p == "all");
    PARTS.iter().filter(|p| all || parts.iter().any(|x| x == *p)).map(|p| p.to_string()).collect()
}

/// Exports the chosen parts ("all" = everything). `path` empty = new file in the backup folder.
#[tauri::command]
pub async fn backup_export(st: S<'_>, parts: Vec<String>, path: Option<String>) -> Result<BackupResult, String> {
    let parts = clean_parts(parts);
    if parts.is_empty() {
        return Err("Choose at least one part to back up.".into());
    }
    let path = match path.filter(|p| !p.trim().is_empty()) {
        Some(p) => PathBuf::from(p),
        None => {
            let ts = chrono_like_stamp();
            backup_dir(&st).join(format!("nava-backup-{ts}.zip"))
        }
    };
    let st2 = st.inner().clone();
    tokio::task::spawn_blocking(move || export(&st2, &parts, &path)).await.map_err(|e| e.to_string())?.map_err(|e| format!("Backup failed: {e:#}"))
}

/// Local time stamp YYYY-MM-DD-HHMM without a date crate (Windows local offset via the C runtime is not needed:
/// UTC is fine for a file name, and it sorts).
fn chrono_like_stamp() -> String {
    let secs = now_secs();
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    // civil-from-days (Howard Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}-{:02}{:02}", rem / 3600, (rem % 3600) / 60)
}

// ---------------------------------------------------------------- inspect / list

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct BackupInfo {
    pub path: String,
    pub name: String,
    pub bytes: u64,
    pub created: i64,
    pub version: String,
    pub parts: Vec<String>,
    pub counts: Map<String, Value>,
}

fn read_manifest(path: &Path) -> Result<BackupInfo> {
    let f = std::fs::File::open(path).with_context(|| format!("cannot open {}", path.display()))?;
    let mut z = zip::ZipArchive::new(f).map_err(|_| anyhow!("This is not a Nava backup (.zip) file."))?;
    let mut s = String::new();
    z.by_name("manifest.json").map_err(|_| anyhow!("This zip has no Nava manifest."))?.read_to_string(&mut s)?;
    let m: Value = serde_json::from_str(&s)?;
    if m.get("app").and_then(Value::as_str) != Some("nava") {
        return Err(anyhow!("This is not a Nava backup."));
    }
    Ok(BackupInfo {
        path: path.to_string_lossy().into_owned(),
        name: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        bytes: std::fs::metadata(path).map(|m| m.len()).unwrap_or(0),
        created: m.get("created").and_then(Value::as_i64).unwrap_or(0),
        version: m.get("version").and_then(Value::as_str).unwrap_or("").into(),
        parts: m.get("parts").and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default(),
        counts: m.get("counts").and_then(Value::as_object).cloned().unwrap_or_default(),
    })
}

#[tauri::command]
pub async fn backup_inspect(path: String) -> Result<BackupInfo, String> {
    tokio::task::spawn_blocking(move || read_manifest(Path::new(&path))).await.map_err(|e| e.to_string())?.map_err(|e| e.to_string())
}

/// Backups in the backup folder, newest first.
#[tauri::command]
pub async fn backup_list(st: S<'_>) -> Result<Vec<BackupInfo>, String> {
    let dir = backup_dir(&st);
    tokio::task::spawn_blocking(move || {
        let mut v: Vec<BackupInfo> = std::fs::read_dir(&dir)
            .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("zip"))).filter_map(|p| read_manifest(&p).ok()).collect())
            .unwrap_or_default();
        v.sort_by(|a, b| b.created.cmp(&a.created));
        v.truncate(30);
        v
    })
    .await
    .map_err(|e| e.to_string())
}

/// Native Save / Open dialog for a backup file. Returns None when cancelled.
#[tauri::command]
pub async fn backup_pick(st: S<'_>, save: bool) -> Result<Option<String>, String> {
    let dir = backup_dir(&st);
    let _ = std::fs::create_dir_all(&dir);
    let name = format!("nava-backup-{}.zip", chrono_like_stamp());
    tokio::task::spawn_blocking(move || {
        let d = rfd::FileDialog::new().set_directory(&dir).add_filter("Nava backup", &["zip"]);
        let p = if save { d.set_file_name(&name).save_file() } else { d.pick_file() };
        p.map(|p| p.to_string_lossy().into_owned())
    })
    .await
    .map_err(|e| e.to_string())
}

// ---------------------------------------------------------------- import

fn read_json(z: &mut zip::ZipArchive<std::fs::File>, name: &str) -> Option<Value> {
    let mut f = z.by_name(name).ok()?;
    let mut s = String::new();
    f.read_to_string(&mut s).ok()?;
    serde_json::from_str(&s).ok()
}

fn import(app: &AppHandle, path: &Path, parts: &HashSet<String>, replace: bool) -> Result<BackupResult> {
    let info = read_manifest(path)?;
    let st = app.state::<Arc<AppState>>().inner().clone();
    let f = std::fs::File::open(path)?;
    let mut z = zip::ZipArchive::new(f)?;
    let mut counts = Map::new();
    let parts: HashSet<String> = parts.iter().filter(|p| info.parts.contains(p)).cloned().collect();

    if parts.contains("settings") {
        if let Some(v) = read_json(&mut z, "settings.json") {
            let mut s: crate::settings::Settings = serde_json::from_value(v).context("settings.json in the backup is invalid")?;
            // Paths from another PC may not exist here: keep this PC's download folder when the backup's is missing.
            {
                let cur = st.settings.read();
                if !Path::new(&s.download_dir).is_dir() {
                    s.download_dir = cur.download_dir.clone();
                }
                s.version = cur.version;
            }
            if s.active_profile().is_none() {
                if let Some(p) = s.proxies.first() {
                    s.active_proxy = p.id.clone();
                }
            }
            s.save();
            let mcp = s.ai.mcp;
            *st.settings.write() = s;
            crate::ai::mcp::write_discovery(st.port, &st.token, mcp);
            counts.insert("settings".into(), json!(1));
        }
    }
    if parts.contains("radio") {
        if let Some(Value::Array(a)) = read_json(&mut z, "radio_favorites.json") {
            let path = paths::roaming_root().join("radio_favorites.json");
            let mut cur: Vec<Value> = if replace { vec![] } else { std::fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() };
            let mut n = 0;
            for s in a {
                let id = s.get("uuid").cloned();
                if !cur.iter().any(|c| c.get("uuid") == id.as_ref()) {
                    cur.push(s);
                    n += 1;
                }
            }
            std::fs::write(&path, serde_json::to_vec(&cur)?)?;
            counts.insert("radio".into(), json!(n));
        }
    }
    let mut db = open_db()?;
    if needs_meta(&parts) {
        if let Some(Value::Array(rows)) = read_json(&mut z, "db/track_meta.json") {
            // shared metadata: never emptied, newer backup info only fills gaps
            restore(&mut db, "track_meta", &rows, false)?;
        }
    }
    for p in parts.iter().filter(|p| !tables_of(p).is_empty()) {
        let mut n = 0;
        for t in tables_of(p) {
            if let Some(Value::Array(rows)) = read_json(&mut z, &format!("db/{t}.json")) {
                let k = restore(&mut db, t, &rows, replace)?;
                if *t == tables_of(p)[0] {
                    n = k;
                }
            }
        }
        counts.insert(p.clone(), json!(n));
    }
    drop(db);

    if parts.contains("files") {
        let root = PathBuf::from(st.settings.read().download_dir.clone());
        let mut n = 0;
        for i in 0..z.len() {
            let mut e = z.by_index(i)?;
            if !e.is_file() || !e.name().starts_with("files/") {
                continue;
            }
            let Some(safe) = e.enclosed_name() else { continue };
            let Ok(rel) = safe.strip_prefix("files") else { continue };
            let dest = root.join(rel);
            if dest.metadata().is_ok_and(|m| m.len() == e.size()) {
                continue;
            }
            if let Some(d) = dest.parent() {
                std::fs::create_dir_all(d)?;
            }
            let tmp = dest.with_extension("nava-restore");
            let mut out = std::fs::File::create(&tmp)?;
            std::io::copy(&mut e, &mut out)?;
            drop(out);
            std::fs::rename(&tmp, &dest)?;
            n += 1;
        }
        counts.insert("files".into(), json!(n));
        // Index the restored songs.
        let st2 = st.clone();
        std::thread::spawn(move || {
            let folders = crate::commands::scan_folders(&st2.settings.read());
            st2.library.scan(&folders);
        });
    }
    let mut list: Vec<String> = parts.into_iter().collect();
    list.sort_by_key(|p| PARTS.iter().position(|x| x == p).unwrap_or(99));
    tracing::info!("backup imported from {} (parts {:?}, replace={replace})", path.display(), list);
    Ok(BackupResult { path: path.to_string_lossy().into_owned(), bytes: info.bytes, parts: list, counts })
}

/// Imports the chosen parts of a backup. mode "merge" (default: keeps what is here and adds the rest)
/// or "replace" (the chosen parts are replaced by the backup's).
#[tauri::command]
pub async fn backup_import(app: AppHandle, path: String, parts: Vec<String>, mode: Option<String>) -> Result<BackupResult, String> {
    let parts = clean_parts(parts);
    if parts.is_empty() {
        return Err("Choose at least one part to restore.".into());
    }
    let replace = mode.as_deref() == Some("replace");
    tokio::task::spawn_blocking(move || import(&app, Path::new(&path), &parts, replace)).await.map_err(|e| e.to_string())?.map_err(|e| format!("Restore failed: {e:#}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_all_expands() {
        assert_eq!(clean_parts(vec!["all".into()]).len(), PARTS.len());
        let p = clean_parts(vec!["favorites".into(), "bogus".into()]);
        assert!(p.contains("favorites") && p.len() == 1);
    }

    #[test]
    fn stamp_shape() {
        let s = chrono_like_stamp();
        assert_eq!(s.len(), 15);
        assert!(s.starts_with("20"));
    }

    #[test]
    fn dump_and_restore_roundtrip() {
        let mut c = Connection::open_in_memory().expect("db");
        crate::history::init_schema(&c).expect("schema");
        c.execute("INSERT INTO favorites (track_id, at) VALUES ('abc', 5)", []).expect("ins");
        c.execute("INSERT INTO play_history (track_id, started, played_ms, completed) VALUES ('abc', 10, 1000, 1)", []).expect("ins");
        let fav = dump(&c, "favorites").expect("dump");
        let hist = dump(&c, "play_history").expect("dump");
        assert_eq!(fav.len(), 1);
        assert_eq!(restore(&mut c, "favorites", &fav, false).expect("merge"), 0);
        assert_eq!(restore(&mut c, "play_history", &hist, false).expect("merge"), 0);
        assert_eq!(restore(&mut c, "favorites", &fav, true).expect("replace"), 1);
        let n: i64 = c.query_row("SELECT COUNT(*) FROM play_history", [], |r| r.get(0)).expect("count");
        assert_eq!(n, 1);
    }
}
