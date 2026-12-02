//! Play history, Favorites (local star), smart playlists and Smart cleanup.
//! All data lives in the same SQLite file as the local library.
use anyhow::{anyhow, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::auth::now;
use crate::innertube::{Collection, Item};
use crate::library::{Library, PREFIX};

pub fn init_schema(c: &Connection) -> Result<()> {
    c.execute_batch(
        "CREATE TABLE IF NOT EXISTS play_history (
            id INTEGER PRIMARY KEY AUTOINCREMENT, track_id TEXT NOT NULL, started INTEGER NOT NULL,
            played_ms INTEGER NOT NULL, completed INTEGER NOT NULL, skipped INTEGER NOT NULL DEFAULT 0);
         CREATE INDEX IF NOT EXISTS play_history_track ON play_history(track_id);
         CREATE TABLE IF NOT EXISTS track_meta (track_id TEXT PRIMARY KEY, item_json TEXT NOT NULL, added_at INTEGER NOT NULL DEFAULT 0);
         CREATE TABLE IF NOT EXISTS favorites (track_id TEXT PRIMARY KEY, at INTEGER NOT NULL);
         CREATE TABLE IF NOT EXISTS keep_tracks (track_id TEXT PRIMARY KEY, at INTEGER NOT NULL);
         CREATE TABLE IF NOT EXISTS cleanup_removed (
            id INTEGER PRIMARY KEY AUTOINCREMENT, track_id TEXT NOT NULL, source TEXT NOT NULL, idx INTEGER NOT NULL DEFAULT 0,
            item_json TEXT NOT NULL, reason TEXT NOT NULL, at INTEGER NOT NULL);
         CREATE TABLE IF NOT EXISTS lib_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS blocked (track_id TEXT PRIMARY KEY, at INTEGER NOT NULL);
         CREATE TABLE IF NOT EXISTS track_genre (track_id TEXT PRIMARY KEY, genre TEXT NOT NULL, source TEXT NOT NULL, at INTEGER NOT NULL);",
    )?;
    Ok(())
}

pub const SMART_RULES: &[(&str, &str)] = &[
    ("most", "Most played"),
    ("recent", "Recently added"),
    ("offline", "Offline ready"),
    ("repeat", "On repeat"),
    ("persian", "Persian"),
];

pub fn smart_label(rule: &str) -> &'static str {
    match rule {
        "most" => "Top 50 by completed plays",
        "recent" => "Last 50 songs you liked, starred or added",
        "offline" => "Cached, downloaded and local - plays with no internet",
        "repeat" => "Played 3+ times in the last 14 days",
        "persian" => "Songs with Persian titles or artists",
        _ => "Smart playlist",
    }
}

pub fn is_persian(s: &str) -> bool {
    s.chars().any(|c| matches!(c as u32, 0x0600..=0x06FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub item: Item,
    /// Unix seconds of the most recent completed play.
    pub last: i64,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemovedEntry {
    pub id: i64,
    pub item: Item,
    pub source: String,
    pub reason: String,
    pub at: i64,
}

/// Editable Smart cleanup rules (from Settings).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct CleanupRules {
    pub enabled: bool,
    pub unplayed_days: u32,
    pub min_unfinished: u32,
    pub max_completion_pct: u32,
    pub grace_days: u32,
}

impl Default for CleanupRules {
    fn default() -> Self {
        Self { enabled: true, unplayed_days: 20, min_unfinished: 8, max_completion_pct: 30, grace_days: 14 }
    }
}

/// Play stats of one track, as used by the cleanup rules.
#[derive(Debug, Clone, Copy, Default)]
pub struct PlayStats {
    pub last_played: Option<i64>,
    pub total: u32,
    pub unfinished: u32,
    pub completed: u32,
}

const DAY: i64 = 86_400;

/// Pure rule check: Some(reason) when the track should be removed.
pub fn cleanup_reason(now: i64, added_at: i64, st: &PlayStats, kept: bool, r: &CleanupRules) -> Option<String> {
    if !r.enabled || kept {
        return None;
    }
    if added_at > 0 && now - added_at < r.grace_days as i64 * DAY {
        return None;
    }
    let since = st.last_played.unwrap_or(0).max(added_at);
    if since > 0 && now - since >= r.unplayed_days as i64 * DAY {
        return Some(format!("Not played for {} days", (now - since) / DAY));
    }
    if st.total > 0 && st.unfinished >= r.min_unfinished {
        let pct = st.completed * 100 / st.total;
        if pct < r.max_completion_pct {
            return Some(format!("Skipped {} times ({}% finished)", st.unfinished, pct));
        }
    }
    None
}

fn tid(item: &Item) -> Option<&str> {
    item.video_id.as_deref()
}

impl Library {
    // ------------------------------------------------------------ meta + history

    /// Remembers a track's metadata; `added` also stamps it as "recently added".
    pub fn remember(&self, item: &Item, added: bool) {
        let Some(id) = tid(item) else { return };
        let mut it = item.clone();
        it.cached = false;
        let json = serde_json::to_string(&it).unwrap_or_default();
        let at = if added { now() as i64 } else { 0 };
        let _ = self.db.lock().execute(
            "INSERT INTO track_meta(track_id,item_json,added_at) VALUES(?1,?2,?3)
             ON CONFLICT(track_id) DO UPDATE SET item_json=?2, added_at=MAX(added_at, ?3)",
            params![id, json, at],
        );
    }

    pub fn item_for(&self, id: &str) -> Option<Item> {
        if let Some(hex) = id.strip_prefix(PREFIX) {
            return self.item(hex);
        }
        let j: Option<String> = self.db.lock().query_row("SELECT item_json FROM track_meta WHERE track_id=?1", [id], |r| r.get(0)).optional().ok().flatten();
        j.and_then(|s| serde_json::from_str(&s).ok())
    }

    pub fn record_play(&self, item: &Item, started: i64, played_ms: i64, completed: bool) {
        let Some(id) = tid(item) else { return };
        self.remember(item, false);
        let _ = self.db.lock().execute(
            "INSERT INTO play_history(track_id,started,played_ms,completed,skipped) VALUES(?1,?2,?3,?4,?5)",
            params![id, started, played_ms.max(0), completed as i64, (!completed) as i64],
        );
    }

    /// Completed plays, newest first, one row per track.
    pub fn last_listened(&self, limit: usize) -> Vec<HistoryEntry> {
        let rows: Vec<(String, i64, i64)> = {
            let db = self.db.lock();
            let Ok(mut s) = db.prepare(
                "SELECT track_id, MAX(started), COUNT(*) FROM play_history WHERE completed=1 GROUP BY track_id ORDER BY MAX(started) DESC LIMIT ?1",
            ) else {
                return vec![];
            };
            s.query_map([limit as i64], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).map(|it| it.flatten().collect()).unwrap_or_default()
        };
        rows.into_iter().filter_map(|(id, last, n)| Some(HistoryEntry { item: self.item_for(&id)?, last, count: n as usize })).collect()
    }

    /// Play stats of every track with history, in one query (MIX / preference scores).
    pub fn all_stats(&self) -> std::collections::HashMap<String, PlayStats> {
        let db = self.db.lock();
        let Ok(mut s) = db.prepare("SELECT track_id, MAX(started), COUNT(*), COALESCE(SUM(completed=0),0), COALESCE(SUM(completed),0) FROM play_history GROUP BY track_id") else {
            return Default::default();
        };
        s.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, PlayStats { last_played: r.get(1)?, total: r.get::<_, i64>(2)? as u32, unfinished: r.get::<_, i64>(3)? as u32, completed: r.get::<_, i64>(4)? as u32 }))
        })
        .map(|it| it.flatten().collect())
        .unwrap_or_default()
    }

    pub fn stats(&self, id: &str) -> PlayStats {
        self.db
            .lock()
            .query_row(
                "SELECT MAX(started), COUNT(*), COALESCE(SUM(completed=0),0), COALESCE(SUM(completed),0) FROM play_history WHERE track_id=?1",
                [id],
                |r| Ok(PlayStats { last_played: r.get(0)?, total: r.get::<_, i64>(1)? as u32, unfinished: r.get::<_, i64>(2)? as u32, completed: r.get::<_, i64>(3)? as u32 }),
            )
            .unwrap_or_default()
    }

    // ------------------------------------------------------------ favorites + keep

    pub fn set_favorite(&self, item: &Item, on: bool) {
        let Some(id) = tid(item) else { return };
        if on {
            self.remember(item, true);
            let _ = self.db.lock().execute("INSERT OR IGNORE INTO favorites(track_id,at) VALUES(?1,?2)", params![id, now() as i64]);
        } else {
            let _ = self.db.lock().execute("DELETE FROM favorites WHERE track_id=?1", [id]);
        }
    }

    fn ids(&self, sql: &str) -> Vec<String> {
        let db = self.db.lock();
        db.prepare(sql).and_then(|mut s| s.query_map([], |r| r.get::<_, String>(0)).map(|it| it.flatten().collect())).unwrap_or_default()
    }

    pub fn favorite_ids(&self) -> Vec<String> {
        self.ids("SELECT track_id FROM favorites ORDER BY at DESC")
    }

    pub fn favorites(&self) -> Vec<Item> {
        self.favorite_ids().iter().filter_map(|id| self.item_for(id)).collect()
    }

    // ------------------------------------------------------------ dislike (blocked) + genres

    /// Dislike: the song is hidden everywhere, never queued and never downloaded. Also drops its star.
    pub fn set_blocked(&self, item: &Item, on: bool) {
        let Some(id) = tid(item) else { return };
        self.remember(item, false);
        let db = self.db.lock();
        if on {
            let _ = db.execute("INSERT OR IGNORE INTO blocked(track_id,at) VALUES(?1,?2)", params![id, now() as i64]);
            let _ = db.execute("DELETE FROM favorites WHERE track_id=?1", [id]);
        } else {
            let _ = db.execute("DELETE FROM blocked WHERE track_id=?1", [id]);
        }
    }

    pub fn blocked_ids(&self) -> Vec<String> {
        self.ids("SELECT track_id FROM blocked ORDER BY at DESC")
    }

    pub fn blocked_set(&self) -> std::collections::HashSet<String> {
        self.blocked_ids().into_iter().collect()
    }

    pub fn blocked(&self) -> Vec<Item> {
        self.blocked_ids().iter().filter_map(|id| self.item_for(id)).collect()
    }

    pub fn genre_of(&self, id: &str) -> Option<(String, String)> {
        self.db.lock().query_row("SELECT genre, source FROM track_genre WHERE track_id=?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional().ok().flatten()
    }

    pub fn set_genre(&self, id: &str, genre: &str, source: &str) {
        let _ = self.db.lock().execute(
            "INSERT INTO track_genre(track_id,genre,source,at) VALUES(?1,?2,?3,?4)
             ON CONFLICT(track_id) DO UPDATE SET genre=?2, source=?3, at=?4",
            params![id, genre, source, now() as i64],
        );
    }

    pub fn set_keep(&self, item: &Item, on: bool) {
        let Some(id) = tid(item) else { return };
        self.remember(item, false);
        let db = self.db.lock();
        let _ = if on {
            db.execute("INSERT OR IGNORE INTO keep_tracks(track_id,at) VALUES(?1,?2)", params![id, now() as i64])
        } else {
            db.execute("DELETE FROM keep_tracks WHERE track_id=?1", [id])
        };
    }

    pub fn keep_ids(&self) -> Vec<String> {
        self.ids("SELECT track_id FROM keep_tracks")
    }

    // ------------------------------------------------------------ smart playlists

    pub fn meta_get(&self, key: &str) -> Option<String> {
        self.db.lock().query_row("SELECT value FROM lib_meta WHERE key=?1", [key], |r| r.get(0)).optional().ok().flatten()
    }

    pub fn meta_set(&self, key: &str, v: &str) {
        let _ = self.db.lock().execute("INSERT INTO lib_meta(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=?2", params![key, v]);
    }

    /// First run: the default smart playlists plus an empty "My mix" (all deletable).
    pub fn ensure_default_playlists(&self) {
        if self.meta_get("defaults_v1").is_some() {
            return;
        }
        let t = now() as i64;
        {
            let db = self.db.lock();
            for (i, (rule, name)) in SMART_RULES.iter().enumerate() {
                let _ = db.execute(
                    "INSERT INTO local_playlists(id,name,yt_id,items_json,created,updated,smart) VALUES(?1,?2,NULL,'[]',?3,?3,?4)",
                    params![format!("smart-{rule}"), name, t + i as i64, rule],
                );
            }
            let _ = db.execute(
                "INSERT INTO local_playlists(id,name,yt_id,items_json,created,updated,smart) VALUES('my-mix','My mix',NULL,'[]',?1,?1,NULL)",
                params![t + 10],
            );
        }
        self.meta_set("defaults_v1", "1");
    }

    pub fn smart_rule(&self, id: &str) -> Option<String> {
        self.db.lock().query_row("SELECT smart FROM local_playlists WHERE id=?1", [id], |r| r.get::<_, Option<String>>(0)).optional().ok().flatten().flatten()
    }

    fn top_ids(&self, sql: &str, arg: i64) -> Vec<String> {
        let db = self.db.lock();
        db.prepare(sql).and_then(|mut s| s.query_map([arg], |r| r.get::<_, String>(0)).map(|it| it.flatten().collect())).unwrap_or_default()
    }

    /// Tracks of a smart playlist. `cached` = fully cached YouTube tracks, `liked` = local likes.
    pub fn smart_items(&self, rule: &str, cached: &[Item], liked: &[Item]) -> Vec<Item> {
        let by_ids = |ids: Vec<String>| -> Vec<Item> { ids.iter().filter_map(|id| self.item_for(id)).collect() };
        let mut out: Vec<Item> = match rule {
            "most" => by_ids(self.top_ids(
                "SELECT track_id FROM play_history WHERE completed=1 GROUP BY track_id ORDER BY COUNT(*) DESC, MAX(started) DESC LIMIT ?1",
                50,
            )),
            "recent" => by_ids(self.top_ids("SELECT track_id FROM track_meta WHERE added_at>0 ORDER BY added_at DESC LIMIT ?1", 50)),
            "repeat" => by_ids(self.top_ids(
                "SELECT track_id FROM play_history WHERE completed=1 AND started>=?1 GROUP BY track_id HAVING COUNT(*)>=3 ORDER BY COUNT(*) DESC",
                now() as i64 - 14 * DAY,
            )),
            "offline" => {
                let mut v: Vec<Item> = cached.to_vec();
                v.extend(self.tracks(None, 2000));
                v
            }
            "persian" => {
                let mut pool: Vec<Item> = by_ids(self.ids("SELECT track_id FROM track_meta"));
                pool.extend(cached.iter().cloned());
                pool.extend(liked.iter().cloned());
                pool.extend(self.tracks(None, 5000));
                pool.into_iter()
                    .filter(|i| is_persian(&i.title) || is_persian(&i.subtitle) || i.artists.iter().any(|a| is_persian(&a.name)))
                    .collect()
            }
            _ => vec![],
        };
        let mut seen = std::collections::HashSet::new();
        out.retain(|i| i.video_id.as_ref().is_some_and(|v| seen.insert(v.clone())));
        out
    }

    pub fn smart_collection(&self, id: &str, rule: &str, cached: &[Item], liked: &[Item]) -> Result<Collection> {
        let (name, _, _) = self.load_items(id)?;
        let tracks = self.smart_items(rule, cached, liked);
        Ok(Collection {
            id: id.into(),
            kind: "smartPlaylist".into(),
            title: name,
            subtitle: format!("{} tracks", tracks.len()),
            second_subtitle: format!("Smart playlist - {}", smart_label(rule)),
            description: String::new(),
            thumbnail: tracks.iter().find_map(|t| t.thumbnail.clone()),
            playlist_id: None,
            tracks,
        })
    }

    // ------------------------------------------------------------ smart cleanup

    fn playlist_rows(&self) -> Vec<(String, i64)> {
        let db = self.db.lock();
        db.prepare("SELECT id, created FROM local_playlists WHERE smart IS NULL")
            .and_then(|mut s| s.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).map(|it| it.flatten().collect()))
            .unwrap_or_default()
    }

    fn added_at(&self, id: &str) -> i64 {
        self.db.lock().query_row("SELECT added_at FROM track_meta WHERE track_id=?1", [id], |r| r.get(0)).optional().ok().flatten().unwrap_or(0)
    }

    fn log_removed(&self, item: &Item, source: &str, idx: usize, reason: &str) {
        let _ = self.db.lock().execute(
            "INSERT INTO cleanup_removed(track_id,source,idx,item_json,reason,at) VALUES(?1,?2,?3,?4,?5,?6)",
            params![tid(item).unwrap_or_default(), source, idx as i64, serde_json::to_string(item).unwrap_or_default(), reason, now() as i64],
        );
    }

    /// Runs the rules over Favorites, local likes (`liked`: item + liked_at) and manual local playlists.
    /// Favorites and playlists are changed here; returns the liked items the caller must un-like.
    pub fn run_cleanup(&self, rules: &CleanupRules, liked: &[(Item, i64)]) -> (usize, Vec<Item>) {
        if !rules.enabled {
            return (0, vec![]);
        }
        let t = now() as i64;
        let keep: std::collections::HashSet<String> = self.keep_ids().into_iter().collect();
        let mut n = 0;
        let fav_rows: Vec<(String, i64)> = {
            let db = self.db.lock();
            db.prepare("SELECT track_id, at FROM favorites")
                .and_then(|mut s| s.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).map(|it| it.flatten().collect()))
                .unwrap_or_default()
        };
        for (id, at) in fav_rows {
            if let Some(reason) = cleanup_reason(t, at, &self.stats(&id), keep.contains(&id), rules) {
                if let Some(item) = self.item_for(&id) {
                    self.log_removed(&item, "favorites", 0, &reason);
                    self.set_favorite(&item, false);
                    n += 1;
                }
            }
        }
        let mut unlike = vec![];
        for (item, at) in liked {
            let Some(id) = tid(item) else { continue };
            if let Some(reason) = cleanup_reason(t, *at, &self.stats(id), keep.contains(id), rules) {
                self.log_removed(item, "liked", 0, &reason);
                unlike.push(item.clone());
                n += 1;
            }
        }
        for (pid, created) in self.playlist_rows() {
            let Ok((_, _, items)) = self.load_items(&pid) else { continue };
            let mut kept_items = Vec::with_capacity(items.len());
            let mut changed = false;
            for (i, item) in items.into_iter().enumerate() {
                let id = tid(&item).unwrap_or_default().to_string();
                let added = self.added_at(&id).max(created);
                match cleanup_reason(t, added, &self.stats(&id), keep.contains(&id), rules) {
                    Some(reason) => {
                        self.log_removed(&item, &format!("playlist:{pid}"), i, &reason);
                        changed = true;
                        n += 1;
                    }
                    None => kept_items.push(item),
                }
            }
            if changed {
                let _ = self.save_items(&pid, &kept_items);
            }
        }
        let _ = self.db.lock().execute("DELETE FROM cleanup_removed WHERE at < ?1", [t - 60 * DAY]);
        (n, unlike)
    }

    pub fn removed(&self) -> Vec<RemovedEntry> {
        let db = self.db.lock();
        db.prepare("SELECT id, item_json, source, reason, at FROM cleanup_removed ORDER BY at DESC, id DESC")
            .and_then(|mut s| {
                s.query_map([], |r| {
                    let j: String = r.get(1)?;
                    Ok((r.get::<_, i64>(0)?, j, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, i64>(4)?))
                })
                .map(|it| it.flatten().collect::<Vec<_>>())
            })
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(id, j, source, reason, at)| Some(RemovedEntry { id, item: serde_json::from_str(&j).ok()?, source, reason, at }))
            .collect()
    }

    /// Restores one removed entry; returns it so the caller can re-like on YouTube when needed.
    pub fn restore(&self, id: i64) -> Result<RemovedEntry> {
        let e = self.removed().into_iter().find(|x| x.id == id).ok_or_else(|| anyhow!("Already restored"))?;
        if e.source == "favorites" {
            self.set_favorite(&e.item, true);
        } else if let Some(pid) = e.source.strip_prefix("playlist:") {
            let idx: i64 = self.db.lock().query_row("SELECT idx FROM cleanup_removed WHERE id=?1", [id], |r| r.get(0)).unwrap_or(0);
            if let Ok((_, _, mut items)) = self.load_items(pid) {
                items.insert((idx as usize).min(items.len()), e.item.clone());
                let _ = self.save_items(pid, &items);
            }
        }
        // Restored songs get a fresh grace period.
        self.remember(&e.item, true);
        self.set_keep(&e.item, false);
        let _ = self.db.lock().execute("DELETE FROM cleanup_removed WHERE id=?1", [id]);
        Ok(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000;
    fn r() -> CleanupRules {
        CleanupRules::default()
    }

    #[test]
    fn grace_and_keep_protect() {
        let st = PlayStats { last_played: None, total: 20, unfinished: 20, completed: 0 };
        assert!(cleanup_reason(NOW, NOW - 3 * DAY, &st, false, &r()).is_none(), "added 3 days ago is protected");
        assert!(cleanup_reason(NOW, NOW - 200 * DAY, &st, true, &r()).is_none(), "keep list is protected");
        let off = CleanupRules { enabled: false, ..r() };
        assert!(cleanup_reason(NOW, NOW - 200 * DAY, &st, false, &off).is_none());
    }

    #[test]
    fn unplayed_rule() {
        let never = PlayStats::default();
        assert!(cleanup_reason(NOW, NOW - 21 * DAY, &never, false, &r()).is_some());
        assert!(cleanup_reason(NOW, NOW - 15 * DAY, &never, false, &r()).is_none());
        let recent = PlayStats { last_played: Some(NOW - 10 * DAY), total: 1, unfinished: 0, completed: 1 };
        assert!(cleanup_reason(NOW, NOW - 300 * DAY, &recent, false, &r()).is_none(), "played 10 days ago stays");
    }

    #[test]
    fn skip_rule() {
        let skipped = PlayStats { last_played: Some(NOW - DAY), total: 10, unfinished: 9, completed: 1 };
        assert!(cleanup_reason(NOW, NOW - 30 * DAY, &skipped, false, &r()).unwrap().starts_with("Skipped"));
        let few = PlayStats { last_played: Some(NOW - DAY), total: 7, unfinished: 7, completed: 0 };
        assert!(cleanup_reason(NOW, NOW - 30 * DAY, &few, false, &r()).is_none(), "under 8 unfinished plays");
        let liked_enough = PlayStats { last_played: Some(NOW - DAY), total: 20, unfinished: 9, completed: 11 };
        assert!(cleanup_reason(NOW, NOW - 30 * DAY, &liked_enough, false, &r()).is_none(), "55% finished stays");
    }

    /// End to end on a throwaway in-memory library: a favourite stamped 25 days ago (never played) is removed by
    /// the 20-day rule, a fresh one stays, the removal is listed, and Restore brings it back with a new grace period.
    #[test]
    fn cleanup_end_to_end_fake_old_entry() {
        let lib = crate::library::Library::open_memory().unwrap();
        let item = |id: &str| Item { video_id: Some(id.into()), title: id.into(), ..Default::default() };
        lib.set_favorite(&item("old00000000"), true);
        lib.set_favorite(&item("new00000000"), true);
        let old = now() as i64 - 25 * DAY;
        lib.db.lock().execute("UPDATE favorites SET at=?1 WHERE track_id='old00000000'", [old]).unwrap();
        lib.db.lock().execute("UPDATE track_meta SET added_at=?1 WHERE track_id='old00000000'", [old]).unwrap();
        let (n, unlike) = lib.run_cleanup(&CleanupRules::default(), &[]);
        assert_eq!((n, unlike.len()), (1, 0));
        assert_eq!(lib.favorite_ids(), vec!["new00000000".to_string()]);
        let removed = lib.removed();
        assert_eq!(removed.len(), 1);
        assert!(removed[0].reason.starts_with("Not played for 25 days"), "{}", removed[0].reason);
        lib.restore(removed[0].id).unwrap();
        assert!(lib.favorite_ids().contains(&"old00000000".to_string()));
        assert_eq!(lib.run_cleanup(&CleanupRules::default(), &[]).0, 0, "restored song gets a fresh grace period");
    }

    #[test]
    fn persian_detect() {
        assert!(is_persian("محسن چاوشی"));
        assert!(!is_persian("Say You Won't Let Go"));
    }
}
