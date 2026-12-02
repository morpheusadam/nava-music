//! YouTube Music charts (FEmusic_charts): per-country chart playlists, top artists and genre charts.
//!
//! Nothing is hardcoded: the country list, chart playlist ids and genre charts are all discovered from the
//! browse response. Results are cached on disk for 6 hours; rank movement comes from YouTube's own index
//! column when present, otherwise it is computed against the previous distinct fetch of the same chart.
use std::collections::HashMap;
use std::sync::Arc;

use anyhow::{anyhow, Result};
use base64::Engine;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::State;

use crate::innertube::{at, find_all, find_first, parse_responsive, parse_two_row, text, thumb, Item};
use crate::paths;
use crate::state::AppState;

const TTL_SECS: u64 = 6 * 3600;

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Country {
    pub code: String,
    pub name: String,
}

/// A chart playlist found on the charts page (browse it with `chart_list`).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ChartRef {
    pub id: String,
    pub title: String,
    /// songs | daily | weekly | videos | live | trending | genre
    pub kind: String,
    /// songs | videos | trending | genres (the tab it belongs to)
    pub tab: String,
    pub thumbnail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ChartEntry {
    pub rank: u32,
    /// up | down | same | new | "" (unknown)
    pub movement: String,
    pub item: Item,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ChartsPage {
    pub country: String,
    pub country_name: String,
    pub countries: Vec<Country>,
    pub charts: Vec<ChartRef>,
    pub genres: Vec<ChartRef>,
    pub artists: Vec<ChartEntry>,
    pub fetched_at: u64,
    pub cached: bool,
    pub stale: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ChartList {
    pub id: String,
    pub title: String,
    pub thumbnail: Option<String>,
    pub entries: Vec<ChartEntry>,
    pub fetched_at: u64,
    pub cached: bool,
    pub stale: bool,
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

// ---------------------------------------------------------------- parsing

/// Country code from a `formItemEntityKey` (url-encoded base64 of "...country_menu_<digits><CC>...").
fn country_code(key: &str) -> Option<String> {
    let raw = urlencoding::decode(key).ok()?.into_owned();
    let mut s = raw.trim_end_matches('=').to_string();
    while s.len() % 4 != 0 {
        s.push('=');
    }
    let bytes = base64::engine::general_purpose::STANDARD.decode(s).ok()?;
    let re = regex::bytes::Regex::new(r"country_menu_\d+([A-Z]{2})").ok()?;
    let m = re.captures(&bytes)?;
    Some(String::from_utf8_lossy(&m[1]).into_owned())
}

fn classify(title: &str, shelf: &str) -> (&'static str, &'static str) {
    let t = title.to_lowercase();
    if shelf.to_lowercase().contains("genre") {
        ("genre", "genres")
    } else if t.contains("trending") {
        ("trending", "trending")
    } else if t.contains("song") {
        ("songs", "songs")
    } else if t.contains("daily") {
        ("daily", "songs")
    } else if t.contains("live") {
        ("live", "videos")
    } else if t.contains("weekly") {
        ("weekly", "videos")
    } else {
        ("videos", "videos")
    }
}

/// Rank number and movement from a row's `customIndexColumn`.
fn rank_info(r: &Value) -> (Option<u32>, &'static str) {
    let Some(c) = at(r, &["customIndexColumn", "musicCustomIndexColumnRenderer"]) else { return (None, "") };
    let rank = text(c.get("text")).trim().parse::<u32>().ok();
    let icon = at(c, &["icon", "iconType"]).and_then(Value::as_str).unwrap_or("");
    let label = at(c, &["accessibilityData", "accessibilityData", "label"]).and_then(Value::as_str).unwrap_or("").to_lowercase();
    let mv = if label.starts_with("new") || label.contains("new entry") || icon.contains("NEW") {
        "new"
    } else if icon.contains("UP") {
        "up"
    } else if icon.contains("DOWN") {
        "down"
    } else if icon.contains("NEUTRAL") {
        "same"
    } else {
        ""
    };
    (rank, mv)
}

/// Artist radio ("Start mix") playlist id from a row's menu.
fn mix_id(r: &Value) -> Option<String> {
    let mut all = vec![];
    find_all(r, "watchPlaylistEndpoint", &mut all);
    all.iter()
        .filter_map(|w| w.get("playlistId").and_then(Value::as_str))
        .find(|p| p.starts_with("RDEM"))
        .or_else(|| all.iter().filter_map(|w| w.get("playlistId").and_then(Value::as_str)).find(|p| p.starts_with("RD")))
        .map(String::from)
}

pub fn parse_page(v: &Value) -> ChartsPage {
    let mut page = ChartsPage::default();

    // Country picker.
    let mut opts = vec![];
    find_all(v, "musicMultiSelectMenuItemRenderer", &mut opts);
    for o in opts {
        let name = text(o.get("title"));
        let code = o.get("formItemEntityKey").and_then(Value::as_str).and_then(country_code);
        if let Some(code) = code {
            if !name.is_empty() && !page.countries.iter().any(|c| c.code == code) {
                page.countries.push(Country { code, name });
            }
        }
    }
    let selected = find_first(v, "musicSortFilterButtonRenderer").map(|b| text(b.get("title"))).unwrap_or_default();
    if let Some(c) = page.countries.iter().find(|c| c.name == selected) {
        page.country = c.code.clone();
    }
    page.country_name = selected;

    // Shelves.
    let mut shelves = vec![];
    find_all(v, "musicCarouselShelfRenderer", &mut shelves);
    for sh in shelves {
        let title = text(at(sh, &["header", "musicCarouselShelfBasicHeaderRenderer", "title"]));
        let lt = title.to_lowercase();
        if lt.contains("podcast") {
            continue;
        }
        let contents = sh.get("contents").and_then(Value::as_array).cloned().unwrap_or_default();
        if lt.contains("artist") {
            for c in &contents {
                let Some(r) = c.get("musicResponsiveListItemRenderer") else { continue };
                let Some(mut item) = parse_responsive(r) else { continue };
                if item.kind != "artist" {
                    continue;
                }
                item.playlist_id = mix_id(r);
                let (rank, mv) = rank_info(r);
                page.artists.push(ChartEntry { rank: rank.unwrap_or(page.artists.len() as u32 + 1), movement: mv.into(), item });
            }
            continue;
        }
        for c in &contents {
            let Some(r) = c.get("musicTwoRowItemRenderer") else { continue };
            let Some(item) = parse_two_row(r) else { continue };
            if item.kind != "playlist" {
                continue;
            }
            let Some(id) = item.browse_id.clone() else { continue };
            let (kind, tab) = classify(&item.title, &title);
            let cr = ChartRef { id, title: item.title.clone(), kind: kind.into(), tab: tab.into(), thumbnail: item.thumbnail.clone() };
            if kind == "genre" {
                page.genres.push(cr);
            } else {
                page.charts.push(cr);
            }
        }
    }
    // Without a true songs chart the daily chart fills the "Top Songs" tab; with one it moves to videos.
    if page.charts.iter().any(|c| c.kind == "songs") {
        for c in page.charts.iter_mut().filter(|c| c.kind == "daily") {
            c.tab = "videos".into();
        }
    }
    page
}

pub fn parse_list(v: &Value) -> ChartList {
    let mut out = ChartList::default();
    if let Some(h) = find_first(v, "musicResponsiveHeaderRenderer").or_else(|| find_first(v, "musicDetailHeaderRenderer")) {
        out.title = text(h.get("title"));
        out.thumbnail = thumb(h.get("thumbnail"));
    }
    let shelf = find_first(v, "musicPlaylistShelfRenderer").or_else(|| find_first(v, "musicShelfRenderer"));
    let mut rows: Vec<&Value> = vec![];
    if let Some(a) = shelf.and_then(|s| s.get("contents")).and_then(Value::as_array) {
        rows.extend(a.iter().filter_map(|c| c.get("musicResponsiveListItemRenderer")));
    }
    if rows.is_empty() {
        find_all(v, "musicResponsiveListItemRenderer", &mut rows);
    }
    for (i, r) in rows.into_iter().enumerate() {
        let Some(item) = parse_responsive(r) else { continue };
        if item.video_id.is_none() {
            continue;
        }
        let (rank, mv) = rank_info(r);
        out.entries.push(ChartEntry { rank: rank.unwrap_or(i as u32 + 1), movement: mv.into(), item });
    }
    out
}

/// Fills `movement` from the previous distinct fetch when YouTube gave none.
fn derive_movement(entries: &mut [ChartEntry], base: &HashMap<String, u32>) {
    if base.is_empty() || entries.iter().any(|e| !e.movement.is_empty()) {
        return;
    }
    for e in entries.iter_mut() {
        let Some(id) = e.item.video_id.as_ref() else { continue };
        e.movement = match base.get(id) {
            None => "new",
            Some(&old) if old > e.rank => "up",
            Some(&old) if old < e.rank => "down",
            _ => "same",
        }
        .into();
    }
}

// ---------------------------------------------------------------- disk cache

#[derive(Serialize, Deserialize)]
struct Stored<T> {
    at: u64,
    data: T,
    /// Ranks of the previous distinct version (chart lists only).
    #[serde(default)]
    base: HashMap<String, u32>,
}

fn cache_file(key: &str) -> std::path::PathBuf {
    let safe: String = key.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    let dir = paths::local_root().join("cache").join("charts");
    let _ = std::fs::create_dir_all(&dir);
    dir.join(format!("{safe}.json"))
}

fn load<T: DeserializeOwned>(key: &str) -> Option<Stored<T>> {
    serde_json::from_slice(&std::fs::read(cache_file(key)).ok()?).ok()
}

fn save<T: Serialize>(key: &str, s: &Stored<T>) {
    if let Ok(b) = serde_json::to_vec(s) {
        let _ = std::fs::write(cache_file(key), b);
    }
}

// ---------------------------------------------------------------- commands

type S<'a> = State<'a, Arc<AppState>>;

fn valid_browse_id(id: &str) -> bool {
    !id.is_empty() && id.len() < 80 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

async fn fetch_page(st: &AppState, country: &str) -> Result<ChartsPage> {
    let v = st.yt.browse_json(json!({ "browseId": "FEmusic_charts", "formData": { "selectedValues": [country] } })).await?;
    let page = parse_page(&v);
    if page.charts.is_empty() && page.artists.is_empty() && page.genres.is_empty() {
        return Err(anyhow!("YouTube Music returned no charts"));
    }
    Ok(page)
}

#[tauri::command]
pub async fn charts_page(st: S<'_>, country: Option<String>, force: Option<bool>) -> Result<ChartsPage, String> {
    let cc = country.filter(|c| c.len() == 2 && c.chars().all(|x| x.is_ascii_alphabetic())).map(|c| c.to_uppercase()).unwrap_or_else(|| "ZZ".into());
    let key = format!("page-{cc}");
    let old: Option<Stored<ChartsPage>> = load(&key);
    if let Some(o) = &old {
        if !force.unwrap_or(false) && now().saturating_sub(o.at) < TTL_SECS && !o.data.charts.is_empty() {
            let mut p = o.data.clone();
            p.fetched_at = o.at;
            p.cached = true;
            return Ok(p);
        }
    }
    match fetch_page(&st, &cc).await {
        Ok(mut p) => {
            // The response echoes the shown country (Global when the requested one has no chart).
            if p.country.is_empty() {
                p.country = cc.clone();
            }
            p.fetched_at = now();
            save(&key, &Stored { at: p.fetched_at, data: p.clone(), base: HashMap::new() });
            Ok(p)
        }
        Err(e) => match old {
            Some(o) => {
                tracing::warn!("charts page failed, using cache: {e}");
                let mut p = o.data;
                p.fetched_at = o.at;
                p.cached = true;
                p.stale = true;
                Ok(p)
            }
            None => Err(e.to_string()),
        },
    }
}

fn drop_blocked(st: &AppState, mut l: ChartList) -> ChartList {
    let b = st.library.blocked_set();
    if !b.is_empty() {
        l.entries.retain(|e| !e.item.video_id.as_ref().is_some_and(|v| b.contains(v)));
    }
    l
}

#[tauri::command]
pub async fn chart_list(st: S<'_>, id: String, force: Option<bool>) -> Result<ChartList, String> {
    let r = chart_list_raw(&st, id, force).await;
    r.map(|l| drop_blocked(&st, l))
}

async fn chart_list_raw(st: &AppState, id: String, force: Option<bool>) -> Result<ChartList, String> {
    if !valid_browse_id(&id) {
        return Err("bad chart id".into());
    }
    let key = format!("list-{id}");
    let old: Option<Stored<ChartList>> = load(&key);
    if let Some(o) = &old {
        if !force.unwrap_or(false) && now().saturating_sub(o.at) < TTL_SECS && !o.data.entries.is_empty() {
            let mut l = o.data.clone();
            l.fetched_at = o.at;
            l.cached = true;
            return Ok(l);
        }
    }
    let fetched = st.yt.browse_json(json!({ "browseId": id })).await.map_err(|e| e.to_string()).map(|v| parse_list(&v));
    match fetched {
        Ok(mut l) if !l.entries.is_empty() => {
            l.id = id.clone();
            // Baseline = ranks of the previous version, rolled forward only when the chart really changed.
            let ranks = |c: &ChartList| c.entries.iter().filter_map(|e| e.item.video_id.clone().map(|v| (v, e.rank))).collect::<HashMap<_, _>>();
            let base = match &old {
                Some(o) if ranks(&o.data) != ranks(&l) && !o.data.entries.is_empty() => ranks(&o.data),
                Some(o) => o.base.clone(),
                None => HashMap::new(),
            };
            derive_movement(&mut l.entries, &base);
            l.fetched_at = now();
            save(&key, &Stored { at: l.fetched_at, data: l.clone(), base });
            Ok(l)
        }
        Ok(_) | Err(_) if old.is_some() => {
            let o = old.unwrap();
            tracing::warn!("chart {id} refresh failed, using cache");
            let mut l = o.data;
            l.fetched_at = o.at;
            l.cached = true;
            l.stale = true;
            Ok(l)
        }
        Ok(_) => Err("This chart is empty right now".into()),
        Err(e) => Err(e),
    }
}

// ---------------------------------------------------------------- curated "Best of" lists

/// Curated lists: each is the top community playlist YouTube Music finds for every query, merged and deduped.
/// The "mine" lists target the owner's teens and twenties (born ~1991: 2003-2013, Persian decade 1380s).
const PICKS: &[(&str, &[&str])] = &[
    ("persian", &["Top Persian Songs", "Best Persian Songs", "Most Played Persian Songs"]),
    ("kurdish", &["Kurdish Sorani songs", "Most Viewed Kurdish Songs", "Best Kurdish Sorani music"]),
    ("spanish", &["Popular Spanish songs", "Best Spanish Songs", "Latino hits"]),
    ("classical", &["Classical Essentials", "Best of Classical Music Mozart Beethoven", "Greatest classical masterpieces"]),
    ("golden", &["Oldies but Goodies 50's 60's 70's", "Greatest Hits Golden Oldies 60s 70s", "Legendary American singers greatest hits"]),
    ("my-english", &["Top Hits 2000-2013", "Throwback 2000s Hits", "Best of 2010-2013 hits"]),
    ("my-persian", &["Old 2000s Persian music اهنگ های دهه ۸۰", "Persian music 2010-2015", "Persian pop 2000s classics"]),
    ("my-kurdish", &["gorani kurdi kon 2000s", "Kurdish Classics", "Kurdish Old Songs"]),
];

const PICK_TTL: u64 = 24 * 3600;

/// Ids of the curated lists (used by the AI tools).
pub fn pick_ids() -> Vec<&'static str> {
    PICKS.iter().map(|(k, _)| *k).collect()
}

fn norm_title(t: &str) -> String {
    let t = t.to_lowercase();
    let cut = t.find(['(', '[', '|']).unwrap_or(t.len());
    t[..cut].chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Round-robin merge of several playlists: no repeated video, no repeated title, at most `cap` entries.
fn merge_lists(lists: Vec<Vec<Item>>, cap: usize) -> Vec<ChartEntry> {
    let mut out: Vec<ChartEntry> = vec![];
    let mut seen_v = std::collections::HashSet::new();
    let mut seen_t = std::collections::HashSet::new();
    let longest = lists.iter().map(Vec::len).max().unwrap_or(0);
    'outer: for i in 0..longest {
        for l in &lists {
            let Some(it) = l.get(i) else { continue };
            let Some(v) = it.video_id.clone() else { continue };
            let nt = norm_title(&it.title);
            if !seen_v.insert(v) || (!nt.is_empty() && !seen_t.insert(nt)) {
                continue;
            }
            out.push(ChartEntry { rank: out.len() as u32 + 1, movement: String::new(), item: it.clone() });
            if out.len() >= cap {
                break 'outer;
            }
        }
    }
    out
}

async fn build_pick(st: &AppState, queries: &[&str]) -> Result<ChartList> {
    let mut used: Vec<String> = vec![];
    let mut lists = vec![];
    let mut thumb0 = None;
    for q in queries {
        let secs = match st.yt.search(q, Some("playlists")).await {
            Ok(s) => s,
            Err(e) => {
                tracing::warn!("pick search {q:?} failed: {e}");
                continue;
            }
        };
        let pl = secs.iter().flat_map(|s| s.items.iter()).find(|i| {
            i.kind == "playlist" && i.playlist_id.as_ref().is_some_and(|p| !used.contains(p))
        });
        let Some(pl) = pl else { continue };
        let pid = pl.playlist_id.clone().unwrap_or_default();
        used.push(pid.clone());
        match st.yt.playlist(&pid).await {
            Ok(c) => {
                if thumb0.is_none() {
                    thumb0 = pl.thumbnail.clone().or(c.thumbnail.clone());
                }
                lists.push(c.tracks.into_iter().filter(|t| t.video_id.is_some()).collect::<Vec<_>>());
            }
            Err(e) => tracing::warn!("pick playlist {pid} failed: {e}"),
        }
    }
    let entries = merge_lists(lists, 120);
    if entries.is_empty() {
        return Err(anyhow!("YouTube Music returned nothing for this list"));
    }
    Ok(ChartList { thumbnail: thumb0, entries, ..Default::default() })
}

#[tauri::command]
pub async fn chart_pick(st: S<'_>, id: String, force: Option<bool>) -> Result<ChartList, String> {
    let r = chart_pick_raw(&st, id, force).await;
    r.map(|l| drop_blocked(&st, l))
}

async fn chart_pick_raw(st: &AppState, id: String, force: Option<bool>) -> Result<ChartList, String> {
    let Some((_, queries)) = PICKS.iter().find(|(k, _)| *k == id) else { return Err("unknown list".into()) };
    let key = format!("pick-{id}");
    let old: Option<Stored<ChartList>> = load(&key);
    if let Some(o) = &old {
        if !force.unwrap_or(false) && now().saturating_sub(o.at) < PICK_TTL && !o.data.entries.is_empty() {
            let mut l = o.data.clone();
            l.fetched_at = o.at;
            l.cached = true;
            return Ok(l);
        }
    }
    match build_pick(st, queries).await {
        Ok(mut l) => {
            l.id = format!("pick:{id}");
            l.fetched_at = now();
            save(&key, &Stored { at: l.fetched_at, data: l.clone(), base: HashMap::new() });
            Ok(l)
        }
        Err(e) => match old {
            Some(o) => {
                let mut l = o.data;
                l.fetched_at = o.at;
                l.cached = true;
                l.stale = true;
                Ok(l)
            }
            None => Err(e.to_string()),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key_for(cc: &str) -> String {
        let raw = format!("\u{12}'explore_charts_country_menu_316766567{cc} \u{91}\u{1}(\u{1}");
        urlencoding::encode(&base64::engine::general_purpose::STANDARD.encode(raw.as_bytes())).into_owned()
    }

    fn opt(name: &str, cc: &str) -> Value {
        json!({"musicMultiSelectMenuItemRenderer": {"title": {"runs": [{"text": name}]}, "formItemEntityKey": key_for(cc)}})
    }

    fn two_row(title: &str, browse: &str) -> Value {
        json!({"musicTwoRowItemRenderer": {
            "title": {"runs": [{"text": title}]},
            "subtitle": {"runs": [{"text": "Chart"}]},
            "navigationEndpoint": {"browseEndpoint": {"browseId": browse, "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_PLAYLIST"}}}},
            "thumbnailRenderer": {"musicThumbnailRenderer": {"thumbnail": {"thumbnails": [{"url": "https://i.ytimg.com/a.jpg"}]}}}
        }})
    }

    fn song_row(title: &str, vid: &str, rank: &str, icon: Option<&str>, label: &str) -> Value {
        let mut idx = json!({"text": {"runs": [{"text": rank}]}, "accessibilityData": {"accessibilityData": {"label": label}}});
        if let Some(i) = icon {
            idx["icon"] = json!({"iconType": i});
        }
        json!({"musicResponsiveListItemRenderer": {
            "flexColumns": [
                {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": title, "navigationEndpoint": {"watchEndpoint": {"videoId": vid}}}]}}},
                {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "Some Artist"}]}}}
            ],
            "customIndexColumn": {"musicCustomIndexColumnRenderer": idx}
        }})
    }

    #[test]
    fn country_codes_decode() {
        assert_eq!(country_code(&key_for("GB")).as_deref(), Some("GB"));
        assert_eq!(country_code(&key_for("ZZ")).as_deref(), Some("ZZ"));
        assert_eq!(country_code("garbage%3D"), None);
    }

    #[test]
    fn page_parse() {
        let v = json!({"contents": [
            {"musicShelfRenderer": {"subheaders": [{"musicSortFilterButtonRenderer": {"title": {"runs": [{"text": "Global"}]},
                "menu": {"musicMultiSelectMenuRenderer": {"options": [opt("United Kingdom", "GB"), opt("Global", "ZZ"), opt("Global", "ZZ")]}}}}]}},
            {"musicCarouselShelfRenderer": {"header": {"musicCarouselShelfBasicHeaderRenderer": {"title": {"runs": [{"text": "Video charts"}]}}},
                "contents": [two_row("Daily Top Music Videos - Global", "VLPL1"), two_row("Top 100 Music Videos Global", "VLPL2"), two_row("Trending 20 Global", "VLOL3")]}},
            {"musicCarouselShelfRenderer": {"header": {"musicCarouselShelfBasicHeaderRenderer": {"title": {"runs": [{"text": "Genres"}]}}},
                "contents": [two_row("Top 50 Pop Music Videos", "VLPL4")]}},
            {"musicCarouselShelfRenderer": {"header": {"musicCarouselShelfBasicHeaderRenderer": {"title": {"runs": [{"text": "Weekly top podcast shows"}]}}},
                "contents": [two_row("A podcast", "VLPL5")]}},
            {"musicCarouselShelfRenderer": {"header": {"musicCarouselShelfBasicHeaderRenderer": {"title": {"runs": [{"text": "Top artists"}]}}},
                "contents": [{"musicResponsiveListItemRenderer": {
                    "flexColumns": [{"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "Eminem"}]}}},
                                    {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "67M subscribers"}]}}}],
                    "navigationEndpoint": {"browseEndpoint": {"browseId": "UC1", "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_ARTIST"}}}},
                    "menu": {"menuRenderer": {"items": [{"menuNavigationItemRenderer": {"navigationEndpoint": {"watchPlaylistEndpoint": {"playlistId": "RDEMabc"}}}}]}},
                    "customIndexColumn": {"musicCustomIndexColumnRenderer": {"text": {"runs": [{"text": "1"}]}, "icon": {"iconType": "ARROW_CHART_NEUTRAL"}}}
                }}]}}
        ]});
        let p = parse_page(&v);
        assert_eq!(p.country, "ZZ");
        assert_eq!(p.country_name, "Global");
        assert_eq!(p.countries.len(), 2);
        assert_eq!(p.charts.len(), 3);
        assert_eq!(p.charts[0].kind, "daily");
        assert_eq!(p.charts[0].tab, "songs");
        assert_eq!(p.charts[1].tab, "videos");
        assert_eq!(p.charts[2].kind, "trending");
        assert_eq!(p.genres.len(), 1);
        assert_eq!(p.artists.len(), 1);
        assert_eq!(p.artists[0].movement, "same");
        assert_eq!(p.artists[0].item.playlist_id.as_deref(), Some("RDEMabc"));
        assert_eq!(p.artists[0].item.browse_id.as_deref(), Some("UC1"));
    }

    #[test]
    fn list_parse_and_movement() {
        let v = json!({"contents": {"musicPlaylistShelfRenderer": {"contents": [
            song_row("A", "aaaaaaaaaaa", "1", Some("ARROW_DROP_UP"), "Rank increased to 1"),
            song_row("B", "bbbbbbbbbbb", "2", Some("ARROW_DROP_DOWN"), "Rank decreased to 2"),
            song_row("C", "ccccccccccc", "3", None, "3"),
            {"musicResponsiveListItemRenderer": {}}
        ]}}});
        let l = parse_list(&v);
        assert_eq!(l.entries.len(), 3);
        assert_eq!(l.entries[0].movement, "up");
        assert_eq!(l.entries[1].movement, "down");
        assert_eq!(l.entries[2].movement, "");
        assert_eq!(l.entries[2].rank, 3);

        // No YouTube movement at all: computed against the previous ranks.
        let mut plain = parse_list(&json!({"contents": {"musicPlaylistShelfRenderer": {"contents": [
            song_row("A", "aaaaaaaaaaa", "1", None, "1"), song_row("B", "bbbbbbbbbbb", "2", None, "2"), song_row("C", "ccccccccccc", "3", None, "3")]}}}));
        let base: HashMap<String, u32> = [("aaaaaaaaaaa".to_string(), 2), ("bbbbbbbbbbb".to_string(), 1)].into();
        derive_movement(&mut plain.entries, &base);
        assert_eq!(plain.entries[0].movement, "up");
        assert_eq!(plain.entries[1].movement, "down");
        assert_eq!(plain.entries[2].movement, "new");
    }

    #[test]
    fn merge_dedupes_and_interleaves() {
        let it = |t: &str, v: &str| Item { kind: "song".into(), title: t.into(), video_id: Some(v.into()), ..Default::default() };
        let a = vec![it("One (Official Video)", "a1"), it("Two", "a2")];
        let b = vec![it("ONE", "b1"), it("Three", "b3"), it("Two", "a2")];
        let m = merge_lists(vec![a, b], 10);
        let titles: Vec<_> = m.iter().map(|e| e.item.title.as_str()).collect();
        assert_eq!(titles, vec!["One (Official Video)", "Two", "Three"]);
        assert_eq!(m[2].rank, 3);
    }

    #[test]
    fn new_entry_label() {
        let r = song_row("A", "aaaaaaaaaaa", "5", None, "New entry at 5");
        assert_eq!(rank_info(&r["musicResponsiveListItemRenderer"]), (Some(5), "new"));
    }

    #[test]
    fn garbage_does_not_panic() {
        let p = parse_page(&json!({"contents": [1, null, "x"]}));
        assert!(p.charts.is_empty() && p.artists.is_empty());
        let l = parse_list(&json!({}));
        assert!(l.entries.is_empty());
    }

    /// Manual check against a saved live response: NAVA_CHARTS_PAGE / NAVA_CHARTS_LIST=<file>.
    #[test]
    #[ignore]
    fn live_fixture() {
        if let Ok(f) = std::env::var("NAVA_CHARTS_PAGE") {
            let p = parse_page(&serde_json::from_slice(&std::fs::read(f).unwrap()).unwrap());
            println!("country={} {} countries={} charts={:?} genres={} artists={}", p.country, p.country_name, p.countries.len(),
                p.charts.iter().map(|c| format!("{}|{}|{}", c.kind, c.tab, c.title)).collect::<Vec<_>>(), p.genres.len(), p.artists.len());
            if let Some(a) = p.artists.first() { println!("artist0 {} {} {:?} {:?}", a.rank, a.movement, a.item.title, a.item.playlist_id); }
        }
        if let Ok(f) = std::env::var("NAVA_CHARTS_LIST") {
            let l = parse_list(&serde_json::from_slice(&std::fs::read(f).unwrap()).unwrap());
            println!("list title={:?} entries={}", l.title, l.entries.len());
            for e in l.entries.iter().take(3) { println!("{} {} {:?} {:?}", e.rank, e.movement, e.item.title, e.item.video_id); }
        }
    }
}
