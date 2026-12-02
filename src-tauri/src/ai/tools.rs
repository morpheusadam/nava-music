//! Music tools shared by the in-app assistant and the MCP server.
//! Every tool returns JSON; failures come back as `{"error": "..."}` so the model can recover.
use std::collections::HashMap;
use std::sync::Arc;

use parking_lot::Mutex;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};

use super::ToolDef;
use crate::innertube::Item;
use crate::state::AppState;

/// Side effects collected during one assistant answer (shown in the chat).
#[derive(Default)]
pub struct Effects {
    pub tracks: Vec<Item>,
    pub actions: Vec<String>,
}

impl Effects {
    fn show(&mut self, items: &[Item]) {
        for i in items {
            if self.tracks.len() >= 60 {
                break;
            }
            if !self.tracks.iter().any(|t| t.video_id == i.video_id) {
                self.tracks.push(i.clone());
            }
        }
    }
}

// ---------------------------------------------------------------- items seen by the model

/// Every track that went through a tool result, by video id, so later calls can refer to ids only.
static SEEN: Mutex<Option<HashMap<String, Item>>> = parking_lot::const_mutex(None);

pub fn remember(items: &[Item]) {
    let mut g = SEEN.lock();
    let m = g.get_or_insert_with(HashMap::new);
    if m.len() > 4000 {
        m.clear();
    }
    for i in items {
        if let Some(v) = &i.video_id {
            m.insert(v.clone(), i.clone());
        }
    }
}

fn seen(id: &str) -> Option<Item> {
    SEEN.lock().as_ref().and_then(|m| m.get(id).cloned())
}

pub fn artists_of(i: &Item) -> String {
    let a: Vec<&str> = i.artists.iter().map(|r| r.name.as_str()).filter(|n| !n.is_empty()).collect();
    if a.is_empty() {
        i.subtitle.clone()
    } else {
        a.join(", ")
    }
}

fn mmss(s: Option<u32>) -> Value {
    s.map(|s| json!(format!("{}:{:02}", s / 60, s % 60))).unwrap_or(Value::Null)
}

/// Small JSON view of an item (keeps tool results short for the free tier).
fn brief(i: &Item) -> Value {
    let mut v = json!({ "kind": i.kind, "title": i.title });
    if let Some(id) = &i.video_id {
        v["videoId"] = json!(id);
        v["artists"] = json!(artists_of(i));
        if let Some(a) = &i.album {
            if !a.name.is_empty() {
                v["album"] = json!(a.name);
            }
        }
        v["duration"] = mmss(i.duration);
    } else {
        v["subtitle"] = json!(i.subtitle);
    }
    if let Some(p) = &i.playlist_id {
        v["playlistId"] = json!(p);
    }
    if let Some(b) = &i.browse_id {
        v["browseId"] = json!(b);
    }
    v
}

fn briefs(items: &[Item]) -> Value {
    Value::Array(items.iter().map(brief).collect())
}

fn playable(i: &Item) -> bool {
    i.video_id.is_some() && matches!(i.kind.as_str(), "song" | "video" | "local")
}

// ---------------------------------------------------------------- definitions

fn ids_prop() -> Value {
    json!({ "type": "array", "items": { "type": "string" }, "description": "YouTube video ids taken from earlier tool results (never invented)." })
}

/// The tool list (built once).
pub fn defs() -> &'static [ToolDef] {
    static DEFS: std::sync::OnceLock<Vec<ToolDef>> = std::sync::OnceLock::new();
    DEFS.get_or_init(build_defs)
}

fn build_defs() -> Vec<ToolDef> {
    let picks = crate::charts::pick_ids().join(", ");
    let charts_desc = format!(
        "Chart or curated list. Use \"country:XX\" (ISO code, e.g. country:US, country:IR) for a country's top songs, or a curated list id: {picks}."
    );
    vec![
        ToolDef {
            name: "search_music",
            description: "Search YouTube Music. Returns songs (with videoId) or albums/playlists/artists (with browseId/playlistId).",
            schema: json!({ "type": "object", "properties": {
                "query": { "type": "string", "description": "Search text, any language (e.g. 'Googoosh', 'sad persian pop 2000s', '90s rock')." },
                "type": { "type": "string", "enum": ["songs", "videos", "albums", "playlists", "artists"], "description": "What to look for (default songs)." },
                "limit": { "type": "integer", "description": "Max results, 1-30 (default 10)." }
            }, "required": ["query"] }),
        },
        ToolDef {
            name: "play_songs",
            description: "Replace the queue and start playing. Give video_ids (from earlier results) and/or a query (top song results are played).",
            schema: json!({ "type": "object", "properties": {
                "video_ids": ids_prop(),
                "query": { "type": "string", "description": "YouTube Music search used when no ids are given (or to add more)." },
                "limit": { "type": "integer", "description": "How many songs from the query, 1-50 (default 20)." },
                "shuffle": { "type": "boolean", "description": "Shuffle the songs before playing." }
            } }),
        },
        ToolDef {
            name: "add_to_queue",
            description: "Add songs to the queue (at the end, or right after the current song with play_next).",
            schema: json!({ "type": "object", "properties": {
                "video_ids": ids_prop(),
                "query": { "type": "string", "description": "Search used when no ids are given." },
                "limit": { "type": "integer", "description": "How many songs from the query (default 10)." },
                "play_next": { "type": "boolean", "description": "Insert after the current song instead of at the end." }
            } }),
        },
        ToolDef {
            name: "play_collection",
            description: "Play a whole YouTube Music playlist or album (ids from search_music results).",
            schema: json!({ "type": "object", "properties": {
                "id": { "type": "string", "description": "playlistId for a playlist, browseId for an album." },
                "kind": { "type": "string", "enum": ["playlist", "album"] },
                "shuffle": { "type": "boolean" }
            }, "required": ["id", "kind"] }),
        },
        ToolDef {
            name: "similar_songs",
            description: "Songs similar to one song (YouTube Music radio). Defaults to the song now playing.",
            schema: json!({ "type": "object", "properties": {
                "video_id": { "type": "string" },
                "limit": { "type": "integer", "description": "Max results (default 20)." }
            } }),
        },
        ToolDef {
            name: "player_control",
            description: "Control playback: pause, resume, toggle, next, previous.",
            schema: json!({ "type": "object", "properties": {
                "action": { "type": "string", "enum": ["pause", "resume", "toggle", "next", "previous"] }
            }, "required": ["action"] }),
        },
        ToolDef { name: "now_playing", description: "The song playing now (title, artists, videoId, playing or paused).", schema: json!({ "type": "object", "properties": {} }) },
        ToolDef {
            name: "get_favorites",
            description: "The user's starred favourite songs in Nava (their taste).",
            schema: json!({ "type": "object", "properties": { "limit": { "type": "integer", "description": "Default 50." } } }),
        },
        ToolDef {
            name: "get_liked",
            description: "Songs the user liked on YouTube Music (synced copy on this PC).",
            schema: json!({ "type": "object", "properties": { "limit": { "type": "integer", "description": "Default 50." } } }),
        },
        ToolDef {
            name: "get_history",
            description: "Recently listened songs with play counts, newest first.",
            schema: json!({ "type": "object", "properties": { "limit": { "type": "integer", "description": "Default 40." } } }),
        },
        ToolDef {
            name: "get_charts",
            description: "Top songs of a country chart or a curated 'Best of' list.",
            schema: json!({ "type": "object", "properties": {
                "list": { "type": "string", "description": charts_desc },
                "limit": { "type": "integer", "description": "Default 30." }
            }, "required": ["list"] }),
        },
        ToolDef { name: "list_playlists", description: "The user's Nava playlists (id, name, song count).", schema: json!({ "type": "object", "properties": {} }) },
        ToolDef {
            name: "get_playlist",
            description: "Songs of one Nava playlist (id from list_playlists).",
            schema: json!({ "type": "object", "properties": { "id": { "type": "string" } }, "required": ["id"] }),
        },
        ToolDef {
            name: "create_playlist",
            description: "Create a Nava playlist from songs (video_ids from earlier results and/or a query).",
            schema: json!({ "type": "object", "properties": {
                "name": { "type": "string" },
                "video_ids": ids_prop(),
                "query": { "type": "string", "description": "Search whose top songs are added." },
                "limit": { "type": "integer", "description": "Songs from the query (default 25)." },
                "play": { "type": "boolean", "description": "Also start playing it." }
            }, "required": ["name"] }),
        },
        ToolDef {
            name: "add_to_playlist",
            description: "Add songs to an existing Nava playlist.",
            schema: json!({ "type": "object", "properties": { "playlist_id": { "type": "string" }, "video_ids": ids_prop() }, "required": ["playlist_id", "video_ids"] }),
        },
        ToolDef {
            name: "set_favorite",
            description: "Star (on=true) or unstar a song in Nava favourites. Defaults to the song now playing.",
            schema: json!({ "type": "object", "properties": { "video_id": { "type": "string" }, "on": { "type": "boolean" } }, "required": ["on"] }),
        },
        ToolDef {
            name: "set_dislike",
            description: "Dislike (on=true) a song: it is hidden everywhere and never played again. Only when the user asks. on=false removes the dislike.",
            schema: json!({ "type": "object", "properties": { "video_id": { "type": "string" }, "on": { "type": "boolean" } }, "required": ["on"] }),
        },
        ToolDef {
            name: "get_lyrics",
            description: "Lyrics of a song (defaults to the song now playing), to explain or translate it.",
            schema: json!({ "type": "object", "properties": { "video_id": { "type": "string" } } }),
        },
    ]
}

// ---------------------------------------------------------------- helpers

fn arg_str(a: &Value, k: &str) -> Option<String> {
    a.get(k).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(String::from)
}

fn arg_bool(a: &Value, k: &str) -> bool {
    a.get(k).and_then(Value::as_bool).unwrap_or(false)
}

fn arg_limit(a: &Value, def: usize, max: usize) -> usize {
    a.get("limit").and_then(Value::as_u64).map(|n| n as usize).unwrap_or(def).clamp(1, max)
}

fn arg_ids(a: &Value) -> Vec<String> {
    a.get("video_ids")
        .and_then(Value::as_array)
        .map(|v| v.iter().filter_map(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect())
        .unwrap_or_default()
}

fn st(app: &AppHandle) -> Arc<AppState> {
    app.state::<Arc<AppState>>().inner().clone()
}

fn drop_blocked(st: &AppState, items: &mut Vec<Item>) {
    let b = st.library.blocked_set();
    items.retain(|i| !i.video_id.as_ref().is_some_and(|v| b.contains(v)));
}

async fn search_items(app: &AppHandle, query: &str, filter: &str) -> Result<Vec<Item>, String> {
    let secs = crate::commands::search(app.state(), query.to_string(), Some(filter.to_string())).await?;
    let mut out: Vec<Item> = vec![];
    for s in secs {
        for i in s.items {
            let ok = match filter {
                "songs" | "videos" => playable(&i),
                "albums" => matches!(i.kind.as_str(), "album" | "single" | "ep"),
                "playlists" => i.kind == "playlist",
                "artists" => i.kind == "artist",
                _ => true,
            };
            let dup = out.iter().any(|o| (o.video_id.is_some() && o.video_id == i.video_id) || (o.browse_id.is_some() && o.browse_id == i.browse_id && o.video_id.is_none()));
            if ok && !dup {
                out.push(i);
            }
        }
    }
    remember(&out);
    Ok(out)
}

/// Items for ids (from earlier results; unknown ids are looked up through YouTube Music radio).
async fn resolve_ids(app: &AppHandle, ids: &[String]) -> Vec<Item> {
    let st = st(app);
    let mut out = vec![];
    for id in ids.iter().take(100) {
        if let Some(i) = seen(id) {
            out.push(i);
            continue;
        }
        if id.len() == 11 {
            if let Ok(list) = st.yt.next(id, None).await {
                if let Some(i) = list.into_iter().find(|i| i.video_id.as_deref() == Some(id.as_str())) {
                    remember(std::slice::from_ref(&i));
                    out.push(i);
                }
            }
        }
    }
    out
}

/// Tracks from `video_ids` and/or `query`.
async fn gather(app: &AppHandle, a: &Value, def_limit: usize) -> Result<Vec<Item>, String> {
    let mut items = resolve_ids(app, &arg_ids(a)).await;
    if let Some(q) = arg_str(a, "query") {
        let n = arg_limit(a, def_limit, 50);
        let found = search_items(app, &q, "songs").await?;
        for i in found.into_iter().take(n) {
            if !items.iter().any(|x| x.video_id == i.video_id) {
                items.push(i);
            }
        }
    }
    drop_blocked(&st(app), &mut items);
    Ok(items)
}

fn shuffle(items: &mut [Item]) {
    use rand::seq::SliceRandom;
    items.shuffle(&mut rand::thread_rng());
}

fn emit(app: &AppHandle, payload: Value) {
    if let Err(e) = app.emit("ai-action", payload) {
        tracing::warn!("ai-action emit failed: {e}");
    }
}

fn now_item() -> Option<Item> {
    super::now().item
}

async fn target_item(app: &AppHandle, a: &Value) -> Result<Item, String> {
    match arg_str(a, "video_id") {
        Some(id) => resolve_ids(app, &[id.clone()]).await.into_iter().next().ok_or_else(|| format!("Unknown song id {id}. Search for it first.")),
        None => now_item().ok_or_else(|| "Nothing is playing; give a video_id.".to_string()),
    }
}

// ---------------------------------------------------------------- dispatcher

pub async fn call(app: &AppHandle, name: &str, args: &Value, fx: &mut Effects) -> Value {
    match run(app, name, args, fx).await {
        Ok(v) => v,
        Err(e) => {
            tracing::info!("ai tool {name} failed: {e}");
            json!({ "error": e })
        }
    }
}

async fn run(app: &AppHandle, name: &str, a: &Value, fx: &mut Effects) -> Result<Value, String> {
    let st = st(app);
    match name {
        "search_music" => {
            let q = arg_str(a, "query").ok_or("query is required")?;
            let filter = arg_str(a, "type").unwrap_or_else(|| "songs".into());
            if !matches!(filter.as_str(), "songs" | "videos" | "albums" | "playlists" | "artists") {
                return Err("type must be songs, videos, albums, playlists or artists".into());
            }
            let mut items = search_items(app, &q, &filter).await?;
            items.truncate(arg_limit(a, 10, 30));
            Ok(json!({ "results": briefs(&items) }))
        }
        "play_songs" => {
            let mut items = gather(app, a, 20).await?;
            if items.is_empty() {
                return Err("No songs found to play.".into());
            }
            if arg_bool(a, "shuffle") {
                shuffle(&mut items);
            }
            emit(app, json!({ "action": "play", "tracks": items }));
            fx.show(&items);
            fx.actions.push(format!("Playing {} songs", items.len()));
            Ok(json!({ "ok": true, "playing": items.len(), "first": brief(&items[0]) }))
        }
        "add_to_queue" => {
            let items = gather(app, a, 10).await?;
            if items.is_empty() {
                return Err("No songs found to add.".into());
            }
            let next = arg_bool(a, "play_next");
            emit(app, json!({ "action": if next { "queue_next" } else { "queue" }, "tracks": items }));
            fx.show(&items);
            fx.actions.push(format!("Added {} songs to the queue", items.len()));
            Ok(json!({ "ok": true, "added": items.len() }))
        }
        "play_collection" => {
            let id = arg_str(a, "id").ok_or("id is required")?;
            let kind = arg_str(a, "kind").unwrap_or_else(|| "playlist".into());
            let c = if kind == "album" { crate::commands::album(app.state(), id).await? } else { crate::commands::playlist(app.state(), id).await? };
            let mut items: Vec<Item> = c.tracks.into_iter().filter(playable).collect();
            if items.is_empty() {
                return Err("That collection has no playable songs.".into());
            }
            remember(&items);
            if arg_bool(a, "shuffle") {
                shuffle(&mut items);
            }
            emit(app, json!({ "action": "play", "tracks": items }));
            fx.show(&items);
            fx.actions.push(format!("Playing \"{}\"", c.title));
            Ok(json!({ "ok": true, "title": c.title, "playing": items.len() }))
        }
        "similar_songs" => {
            let seed = target_item(app, a).await?;
            let vid = seed.video_id.clone().unwrap_or_default();
            let mut items = crate::commands::up_next(app.state(), vid.clone(), None).await?;
            items.retain(|i| playable(i) && i.video_id.as_deref() != Some(vid.as_str()));
            items.truncate(arg_limit(a, 20, 50));
            remember(&items);
            Ok(json!({ "seed": brief(&seed), "results": briefs(&items) }))
        }
        "player_control" => {
            let act = arg_str(a, "action").ok_or("action is required")?;
            if !matches!(act.as_str(), "pause" | "resume" | "toggle" | "next" | "previous") {
                return Err("action must be pause, resume, toggle, next or previous".into());
            }
            emit(app, json!({ "action": "control", "control": act }));
            fx.actions.push(format!("Player: {act}"));
            Ok(json!({ "ok": true }))
        }
        "now_playing" => {
            let n = super::now();
            Ok(match &n.item {
                Some(i) => json!({ "playing": n.playing, "song": brief(i), "queueLength": n.queue_len }),
                None => json!({ "playing": false, "song": null }),
            })
        }
        "get_favorites" => {
            let mut items = st.library.favorites();
            drop_blocked(&st, &mut items);
            let total = items.len();
            items.truncate(arg_limit(a, 50, 300));
            remember(&items);
            Ok(json!({ "total": total, "songs": briefs(&items) }))
        }
        "get_liked" => {
            let mut items = st.cache.liked_items();
            drop_blocked(&st, &mut items);
            let total = items.len();
            items.truncate(arg_limit(a, 50, 300));
            remember(&items);
            Ok(json!({ "total": total, "songs": briefs(&items) }))
        }
        "get_history" => {
            let mut h = crate::commands::last_listened(app.state());
            h.truncate(arg_limit(a, 40, 300));
            let items: Vec<Item> = h.iter().map(|e| e.item.clone()).collect();
            remember(&items);
            let out: Vec<Value> = h
                .iter()
                .map(|e| {
                    let mut v = brief(&e.item);
                    v["plays"] = json!(e.count);
                    v["lastPlayed"] = json!(e.last);
                    v
                })
                .collect();
            Ok(json!({ "songs": out }))
        }
        "get_charts" => {
            let list = arg_str(a, "list").ok_or("list is required")?;
            let n = arg_limit(a, 30, 120);
            let cl = if let Some(cc) = list.strip_prefix("country:") {
                let page = crate::charts::charts_page(app.state(), Some(cc.trim().to_string()), None).await?;
                let pick = page.charts.iter().find(|c| c.kind == "songs" || c.tab == "songs").or_else(|| page.charts.first()).ok_or("No chart for that country.")?;
                let mut l = crate::charts::chart_list(app.state(), pick.id.clone(), None).await?;
                if l.title.is_empty() {
                    l.title = format!("{} - {}", pick.title, page.country_name);
                }
                l
            } else {
                crate::charts::chart_pick(app.state(), list.clone(), None).await?
            };
            let items: Vec<Item> = cl.entries.iter().take(n).map(|e| e.item.clone()).collect();
            remember(&items);
            Ok(json!({ "title": cl.title, "songs": briefs(&items) }))
        }
        "list_playlists" => {
            let v = crate::commands::playlists_list(app.state());
            Ok(json!({ "playlists": v.iter().map(|p| json!({ "id": p.id, "name": p.name, "songs": p.count, "smart": p.smart.is_some() })).collect::<Vec<_>>() }))
        }
        "get_playlist" => {
            let id = arg_str(a, "id").ok_or("id is required")?;
            let c = crate::commands::playlist_get(app.state(), id)?;
            remember(&c.tracks);
            Ok(json!({ "name": c.title, "songs": briefs(&c.tracks) }))
        }
        "create_playlist" => {
            let name = arg_str(a, "name").ok_or("name is required")?;
            let items = gather(app, a, 25).await?;
            if items.is_empty() {
                return Err("No songs found for the playlist.".into());
            }
            let info = crate::commands::playlist_create(app.state(), name.clone(), None, Some(items.clone()))?;
            emit(app, json!({ "action": "playlists-changed", "playlistId": info.id }));
            if arg_bool(a, "play") {
                emit(app, json!({ "action": "play", "tracks": items }));
            }
            fx.show(&items);
            fx.actions.push(format!("Playlist \"{name}\" created ({} songs)", items.len()));
            Ok(json!({ "ok": true, "playlistId": info.id, "songs": items.len() }))
        }
        "add_to_playlist" => {
            let pid = arg_str(a, "playlist_id").ok_or("playlist_id is required")?;
            let items = resolve_ids(app, &arg_ids(a)).await;
            if items.is_empty() {
                return Err("No known songs to add.".into());
            }
            let n = crate::commands::playlist_add(app.state(), pid.clone(), items.clone())?;
            emit(app, json!({ "action": "playlists-changed", "playlistId": pid }));
            fx.show(&items);
            fx.actions.push(format!("Added {} songs to a playlist", items.len()));
            Ok(json!({ "ok": true, "added": n }))
        }
        "set_favorite" => {
            let it = target_item(app, a).await?;
            let on = a.get("on").and_then(Value::as_bool).unwrap_or(true);
            st.library.set_favorite(&it, on);
            emit(app, json!({ "action": "favorite", "videoId": it.video_id, "on": on }));
            fx.actions.push(format!("{} \"{}\"", if on { "Starred" } else { "Unstarred" }, it.title));
            Ok(json!({ "ok": true, "song": brief(&it), "favorite": on }))
        }
        "set_dislike" => {
            let it = target_item(app, a).await?;
            let on = a.get("on").and_then(Value::as_bool).unwrap_or(true);
            crate::commands::block_set(app.state(), it.clone(), on).await?;
            emit(app, json!({ "action": "dislike", "videoId": it.video_id, "on": on }));
            fx.actions.push(format!("{} \"{}\"", if on { "Disliked" } else { "Removed dislike from" }, it.title));
            Ok(json!({ "ok": true, "song": brief(&it), "disliked": on }))
        }
        "get_lyrics" => {
            let it = target_item(app, a).await?;
            let album = it.album.as_ref().map(|r| r.name.clone()).unwrap_or_default();
            let l = crate::commands::lyrics(app.state(), it.video_id.clone(), it.title.clone(), artists_of(&it), album, it.duration).await?;
            let text = if !l.lines.is_empty() { l.lines.iter().map(|x| x.text.as_str()).collect::<Vec<_>>().join("\n") } else { l.plain.unwrap_or_default() };
            if text.trim().is_empty() {
                return Ok(json!({ "song": brief(&it), "lyrics": null, "note": "No lyrics found." }));
            }
            let text: String = text.chars().take(6000).collect();
            Ok(json!({ "song": brief(&it), "lyrics": text }))
        }
        other => Err(format!("Unknown tool {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_names_are_unique_and_schemas_are_objects() {
        let d = defs();
        let mut names: Vec<&str> = d.iter().map(|t| t.name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), d.len());
        assert!(d.iter().all(|t| t.schema["type"] == "object"));
    }

    #[test]
    fn limits_are_clamped() {
        assert_eq!(arg_limit(&json!({ "limit": 500 }), 10, 30), 30);
        assert_eq!(arg_limit(&json!({}), 10, 30), 10);
        assert_eq!(arg_limit(&json!({ "limit": 0 }), 10, 30), 1);
    }
}
