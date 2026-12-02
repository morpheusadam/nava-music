//! YouTube Music InnerTube (WEB_REMIX) client with defensive, layout-tolerant parsers.
use std::sync::Arc;
use std::time::Duration;

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::auth::Auth;
use crate::net::{Net, BROWSER_UA};

const WEB_REMIX_VERSION: &str = "1.20241127.01.00";
const ORIGIN: &str = "https://music.youtube.com";

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Ref {
    pub name: String,
    pub id: Option<String>,
}

/// A generic item: playable track (has `video_id`) or a browsable card.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Item {
    /// song | video | album | single | ep | artist | playlist
    pub kind: String,
    pub title: String,
    pub subtitle: String,
    pub video_id: Option<String>,
    pub browse_id: Option<String>,
    pub playlist_id: Option<String>,
    pub artists: Vec<Ref>,
    pub album: Option<Ref>,
    pub duration: Option<u32>,
    pub thumbnail: Option<String>,
    pub cached: bool,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Section {
    pub title: String,
    /// list | carousel
    pub layout: String,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Collection {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub subtitle: String,
    pub second_subtitle: String,
    pub description: String,
    pub thumbnail: Option<String>,
    pub playlist_id: Option<String>,
    pub tracks: Vec<Item>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ArtistPage {
    pub id: String,
    pub name: String,
    pub description: String,
    pub thumbnail: Option<String>,
    pub sections: Vec<Section>,
}

// ---------------------------------------------------------------- JSON helpers

/// Path navigation where numeric segments index arrays.
pub fn at<'a>(v: &'a Value, path: &[&str]) -> Option<&'a Value> {
    let mut cur = v;
    for seg in path {
        cur = match seg.parse::<usize>() {
            Ok(i) if cur.is_array() => cur.get(i)?,
            _ => cur.get(*seg)?,
        };
    }
    Some(cur)
}

/// Text of a `{runs:[..]}` or `{simpleText:..}` object.
pub fn text(v: Option<&Value>) -> String {
    let Some(v) = v else { return String::new() };
    if let Some(s) = v.get("simpleText").and_then(Value::as_str) {
        return s.to_string();
    }
    if let Some(runs) = v.get("runs").and_then(Value::as_array) {
        return runs.iter().filter_map(|r| r.get("text").and_then(Value::as_str)).collect();
    }
    v.as_str().unwrap_or_default().to_string()
}

fn runs(v: Option<&Value>) -> Vec<&Value> {
    v.and_then(|v| v.get("runs")).and_then(Value::as_array).map(|a| a.iter().collect()).unwrap_or_default()
}

/// Depth-first search for the first value stored under `key`.
pub fn find_first<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    match v {
        Value::Object(m) => {
            if let Some(x) = m.get(key) {
                return Some(x);
            }
            m.values().find_map(|c| find_first(c, key))
        }
        Value::Array(a) => a.iter().find_map(|c| find_first(c, key)),
        _ => None,
    }
}

pub fn find_all<'a>(v: &'a Value, key: &str, out: &mut Vec<&'a Value>) {
    match v {
        Value::Object(m) => {
            for (k, c) in m {
                if k == key {
                    out.push(c);
                } else {
                    find_all(c, key, out);
                }
            }
        }
        Value::Array(a) => a.iter().for_each(|c| find_all(c, key, out)),
        _ => {}
    }
}

/// Picks the largest thumbnail found under `v` and upscales Google-hosted art.
pub fn thumb(v: Option<&Value>) -> Option<String> {
    let t = find_first(v?, "thumbnails")?.as_array()?;
    let url = t.last()?.get("url")?.as_str()?;
    let url = if url.starts_with("//") { format!("https:{url}") } else { url.to_string() };
    Some(upscale(&url, 544))
}

pub fn upscale(url: &str, size: u32) -> String {
    if url.contains("googleusercontent.com") || url.contains("ggpht.com") {
        if let Some(pos) = url.rfind('=') {
            let tail = &url[pos + 1..];
            if tail.starts_with('w') || tail.starts_with('s') {
                return format!("{}=w{size}-h{size}-l90-rj", &url[..pos]);
            }
        }
    }
    url.to_string()
}

pub fn parse_duration(s: &str) -> Option<u32> {
    let s = s.trim();
    if s.is_empty() || !s.contains(':') {
        return None;
    }
    let mut total = 0u32;
    for part in s.split(':') {
        let n: u32 = part.trim().parse().ok()?;
        total = total.checked_mul(60)?.checked_add(n)?;
    }
    Some(total)
}

fn page_type(nav: Option<&Value>) -> Option<&str> {
    nav.and_then(|n| {
        at(n, &["browseEndpoint", "browseEndpointContextSupportedConfigs", "browseEndpointContextMusicConfig", "pageType"])
    })
    .and_then(Value::as_str)
}

fn kind_from_page(pt: &str) -> &'static str {
    match pt {
        "MUSIC_PAGE_TYPE_ALBUM" | "MUSIC_PAGE_TYPE_AUDIOBOOK" => "album",
        "MUSIC_PAGE_TYPE_ARTIST" | "MUSIC_PAGE_TYPE_USER_CHANNEL" | "MUSIC_PAGE_TYPE_LIBRARY_ARTIST" => "artist",
        "MUSIC_PAGE_TYPE_PLAYLIST" => "playlist",
        _ => "other",
    }
}

const TYPE_WORDS: &[&str] = &["Song", "Video", "Album", "Single", "EP", "Playlist", "Artist", "Episode", "Podcast", "Profile"];

fn is_sep(s: &str) -> bool {
    let t = s.trim();
    t.is_empty() || t == "•" || t == "&" || t == ","
}

/// Extracts artists / album / duration from a list of runs.
fn meta_from_runs(rs: &[&Value], item: &mut Item) {
    for r in rs {
        let t = r.get("text").and_then(Value::as_str).unwrap_or_default();
        let nav = r.get("navigationEndpoint");
        match page_type(nav).map(kind_from_page) {
            Some("artist") => item.artists.push(Ref {
                name: t.to_string(),
                id: nav.and_then(|n| at(n, &["browseEndpoint", "browseId"])).and_then(Value::as_str).map(String::from),
            }),
            Some("album") => {
                item.album = Some(Ref {
                    name: t.to_string(),
                    id: nav.and_then(|n| at(n, &["browseEndpoint", "browseId"])).and_then(Value::as_str).map(String::from),
                })
            }
            _ => {
                if item.duration.is_none() {
                    if let Some(d) = parse_duration(t) {
                        item.duration = Some(d);
                    }
                }
            }
        }
    }
}

fn watch_type(we: Option<&Value>) -> Option<&str> {
    we.and_then(|w| at(w, &["watchEndpointMusicSupportedConfigs", "watchEndpointMusicConfig", "musicVideoType"]))
        .and_then(Value::as_str)
}

fn song_or_video(mvt: Option<&str>) -> &'static str {
    match mvt {
        Some("MUSIC_VIDEO_TYPE_OMV") | Some("MUSIC_VIDEO_TYPE_UGC") | Some("MUSIC_VIDEO_TYPE_OFFICIAL_SOURCE_MUSIC") => "video",
        _ => "song",
    }
}

pub fn parse_responsive(r: &Value) -> Option<Item> {
    let flex = r.get("flexColumns")?.as_array()?;
    let col = |i: usize| flex.get(i).and_then(|c| at(c, &["musicResponsiveListItemFlexColumnRenderer", "text"]));
    let title = text(col(0));
    if title.is_empty() {
        return None;
    }
    let mut item = Item { title, ..Default::default() };

    let overlay_we = at(r, &["overlay", "musicItemThumbnailOverlayRenderer", "content", "musicPlayButtonRenderer", "playNavigationEndpoint", "watchEndpoint"]);
    let title_we = runs(col(0)).first().and_then(|x| at(x, &["navigationEndpoint", "watchEndpoint"]));
    item.video_id = overlay_we
        .and_then(|w| w.get("videoId"))
        .or_else(|| at(r, &["playlistItemData", "videoId"]))
        .or_else(|| title_we.and_then(|w| w.get("videoId")))
        .and_then(Value::as_str)
        .map(String::from);

    let nav = r.get("navigationEndpoint");
    let pt = page_type(nav);
    if let Some(pt) = pt {
        item.browse_id = nav.and_then(|n| at(n, &["browseEndpoint", "browseId"])).and_then(Value::as_str).map(String::from);
        item.kind = kind_from_page(pt).to_string();
        // Browse cards are not playable tracks.
        item.video_id = None;
    } else if item.video_id.is_some() {
        item.kind = song_or_video(watch_type(overlay_we).or(watch_type(title_we))).to_string();
    } else {
        return None; // unavailable / greyed-out entries
    }

    let mut sub_runs: Vec<&Value> = vec![];
    for i in 1..flex.len() {
        sub_runs.extend(runs(col(i)));
    }
    let sub_text: Vec<String> = (1..flex.len()).map(|i| text(col(i))).filter(|s| !s.is_empty()).collect();
    item.subtitle = sub_text.join(" • ");
    meta_from_runs(&sub_runs, &mut item);

    // Type word ("Song", "Album", "Single"...) refines the kind.
    if let Some(first) = sub_runs.first().and_then(|x| x.get("text")).and_then(Value::as_str) {
        match first {
            "Single" if item.kind == "album" => item.kind = "single".into(),
            "EP" if item.kind == "album" => item.kind = "ep".into(),
            "Video" if item.video_id.is_some() => item.kind = "video".into(),
            "Episode" | "Podcast" => return None,
            _ => {}
        }
    }
    if item.artists.is_empty() && item.video_id.is_some() {
        if let Some(name) = sub_runs
            .iter()
            .filter_map(|x| x.get("text").and_then(Value::as_str))
            .find(|t| !is_sep(t) && !TYPE_WORDS.contains(t) && parse_duration(t).is_none())
        {
            item.artists.push(Ref { name: name.to_string(), id: None });
        }
    }
    if let Some(fixed) = r.get("fixedColumns").and_then(Value::as_array) {
        for f in fixed {
            if let Some(d) = parse_duration(&text(at(f, &["musicResponsiveListItemFixedColumnRenderer", "text"]))) {
                item.duration = Some(d);
            }
        }
    }
    item.thumbnail = thumb(r.get("thumbnail"));
    if item.kind == "playlist" {
        item.playlist_id = item.browse_id.as_deref().map(|b| b.trim_start_matches("VL").to_string());
    }
    Some(item)
}

pub fn parse_two_row(r: &Value) -> Option<Item> {
    let title = text(r.get("title"));
    if title.is_empty() {
        return None;
    }
    let mut item = Item { title, subtitle: text(r.get("subtitle")), ..Default::default() };
    let nav = r
        .get("navigationEndpoint")
        .or_else(|| runs(r.get("title")).first().and_then(|x| x.get("navigationEndpoint")));
    if let Some(we) = nav.and_then(|n| n.get("watchEndpoint")) {
        item.video_id = we.get("videoId").and_then(Value::as_str).map(String::from);
        item.kind = song_or_video(watch_type(Some(we))).into();
    } else if let Some(wp) = nav.and_then(|n| n.get("watchPlaylistEndpoint")) {
        item.playlist_id = wp.get("playlistId").and_then(Value::as_str).map(String::from);
        item.browse_id = item.playlist_id.as_ref().map(|p| format!("VL{p}"));
        item.kind = "playlist".into();
    } else if let Some(pt) = page_type(nav) {
        item.browse_id = nav.and_then(|n| at(n, &["browseEndpoint", "browseId"])).and_then(Value::as_str).map(String::from);
        item.kind = kind_from_page(pt).into();
        if item.kind == "playlist" {
            item.playlist_id = item.browse_id.as_deref().map(|b| b.trim_start_matches("VL").to_string());
        }
        if item.kind == "album" {
            if item.subtitle.starts_with("Single") {
                item.kind = "single".into();
            } else if item.subtitle.starts_with("EP") {
                item.kind = "ep".into();
            }
        }
    } else {
        return None;
    }
    let sub = runs(r.get("subtitle"));
    meta_from_runs(&sub, &mut item);
    item.thumbnail = thumb(r.get("thumbnailRenderer"));
    Some(item)
}

pub fn parse_panel(r: &Value) -> Option<Item> {
    let video_id = r.get("videoId")?.as_str()?.to_string();
    let mut item = Item {
        kind: "song".into(),
        title: text(r.get("title")),
        subtitle: text(r.get("longBylineText")),
        video_id: Some(video_id),
        ..Default::default()
    };
    let rs = runs(r.get("longBylineText"));
    meta_from_runs(&rs, &mut item);
    if item.artists.is_empty() {
        if let Some(name) = rs.first().and_then(|x| x.get("text")).and_then(Value::as_str) {
            item.artists.push(Ref { name: name.to_string(), id: None });
        }
    }
    item.duration = parse_duration(&text(r.get("lengthText")));
    item.thumbnail = thumb(r.get("thumbnail"));
    item.kind = song_or_video(watch_type(at(r, &["navigationEndpoint", "watchEndpoint"]))).into();
    Some(item)
}

fn item_from(entry: &Value) -> Option<Item> {
    if let Some(r) = entry.get("musicResponsiveListItemRenderer") {
        parse_responsive(r)
    } else if let Some(r) = entry.get("musicTwoRowItemRenderer") {
        parse_two_row(r)
    } else if let Some(r) = entry.get("playlistPanelVideoRenderer") {
        parse_panel(r)
    } else if let Some(r) = at(entry, &["playlistPanelVideoWrapperRenderer", "primaryRenderer", "playlistPanelVideoRenderer"]) {
        parse_panel(r)
    } else {
        None
    }
}

fn items_of(list: Option<&Value>) -> Vec<Item> {
    list.and_then(Value::as_array).map(|a| a.iter().filter_map(item_from).collect()).unwrap_or_default()
}

fn card_shelf(c: &Value) -> Section {
    let mut items = vec![];
    let nav = runs(c.get("title")).first().and_then(|x| x.get("navigationEndpoint")).cloned();
    let mut top = Item { title: text(c.get("title")), subtitle: text(c.get("subtitle")), ..Default::default() };
    top.thumbnail = thumb(c.get("thumbnail"));
    if let Some(nav) = nav {
        if let Some(we) = nav.get("watchEndpoint") {
            top.video_id = we.get("videoId").and_then(Value::as_str).map(String::from);
            top.kind = song_or_video(watch_type(Some(we))).into();
        } else if let Some(pt) = page_type(Some(&nav)) {
            top.kind = kind_from_page(pt).into();
            top.browse_id = at(&nav, &["browseEndpoint", "browseId"]).and_then(Value::as_str).map(String::from);
        }
        meta_from_runs(&runs(c.get("subtitle")), &mut top);
        if top.kind == "song" || top.kind == "video" {
            if top.artists.is_empty() {
                if let Some(n) = runs(c.get("subtitle"))
                    .iter()
                    .filter_map(|x| x.get("text").and_then(Value::as_str))
                    .find(|t| !is_sep(t) && !TYPE_WORDS.contains(t) && parse_duration(t).is_none())
                {
                    top.artists.push(Ref { name: n.into(), id: None });
                }
            }
        }
        if !top.kind.is_empty() && top.kind != "other" {
            items.push(top);
        }
    }
    items.extend(items_of(c.get("contents")));
    Section { title: "Top result".into(), layout: "list".into(), items }
}

/// Walks a browse/search response and returns every shelf it finds.
pub fn collect_sections(v: &Value, out: &mut Vec<Section>) {
    match v {
        Value::Object(m) => {
            for (k, c) in m {
                match k.as_str() {
                    "musicShelfRenderer" | "musicPlaylistShelfRenderer" => {
                        let title = text(c.get("title"));
                        out.push(Section { title, layout: "list".into(), items: items_of(c.get("contents")) });
                    }
                    "musicCarouselShelfRenderer" => {
                        let title = text(at(c, &["header", "musicCarouselShelfBasicHeaderRenderer", "title"]));
                        let items = items_of(c.get("contents"));
                        // "Quick picks"-style shelves hold song rows (musicResponsiveListItemRenderer): show them as a grid.
                        let rows = c.get("contents").and_then(Value::as_array).is_some_and(|a| a.first().is_some_and(|x| x.get("musicResponsiveListItemRenderer").is_some()));
                        out.push(Section { title, layout: if rows { "grid" } else { "carousel" }.into(), items });
                    }
                    "musicImmersiveCarouselShelfRenderer" => {
                        let title = text(at(c, &["header", "musicImmersiveCarouselShelfBasicHeaderRenderer", "title"]));
                        out.push(Section { title, layout: "carousel".into(), items: items_of(c.get("contents")) });
                    }
                    "musicCardShelfRenderer" => out.push(card_shelf(c)),
                    "gridRenderer" => {
                        let title = text(at(c, &["header", "gridHeaderRenderer", "title"]));
                        out.push(Section { title, layout: "carousel".into(), items: items_of(c.get("items")) });
                    }
                    "musicImmersiveHeaderRenderer" | "musicVisualHeaderRenderer" | "musicResponsiveHeaderRenderer" => {}
                    _ => collect_sections(c, out),
                }
            }
        }
        Value::Array(a) => a.iter().for_each(|c| collect_sections(c, out)),
        _ => {}
    }
}

/// True when an InnerTube response carries real items (not an empty shell page).
fn has_content(v: &Value) -> bool {
    [
        "musicTwoRowItemRenderer",
        "musicResponsiveListItemRenderer",
        "playlistPanelVideoRenderer",
        "musicDescriptionShelfRenderer",
        "musicImmersiveHeaderRenderer",
        "musicVisualHeaderRenderer",
        "musicResponsiveHeaderRenderer",
    ]
    .iter()
    .any(|k| find_first(v, k).is_some())
}

fn sections_of(v: &Value) -> Vec<Section> {
    let mut out = vec![];
    collect_sections(v, &mut out);
    out.retain(|s| !s.items.is_empty());
    out
}

fn collection_header(v: &Value, c: &mut Collection) {
    let header = find_first(v, "musicResponsiveHeaderRenderer")
        .or_else(|| find_first(v, "musicDetailHeaderRenderer"))
        .or_else(|| find_first(v, "musicEditablePlaylistDetailHeaderRenderer").and_then(|h| find_first(h, "musicResponsiveHeaderRenderer").or_else(|| find_first(h, "musicDetailHeaderRenderer"))));
    let Some(h) = header else { return };
    c.title = text(h.get("title"));
    let strap = text(h.get("straplineTextOne"));
    let sub = text(h.get("subtitle"));
    c.subtitle = [strap, sub].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" • ");
    c.second_subtitle = text(h.get("secondSubtitle"));
    c.description = find_first(h, "musicDescriptionShelfRenderer")
        .map(|d| text(d.get("description")))
        .unwrap_or_else(|| text(h.get("description")));
    c.thumbnail = thumb(h.get("thumbnail"));
}

fn continuation_token(v: &Value) -> Option<String> {
    find_first(v, "continuationCommand")
        .and_then(|c| c.get("token"))
        .or_else(|| find_first(v, "nextContinuationData").and_then(|c| c.get("continuation")))
        .and_then(Value::as_str)
        .map(String::from)
}

// ---------------------------------------------------------------- client

pub struct InnerTube {
    net: Arc<Net>,
    auth: Arc<Auth>,
    /// visitorData from YouTube, kept per auth state (signed in / out) so feeds stay consistent.
    visitor: parking_lot::RwLock<Option<(bool, String)>>,
    account: parking_lot::RwLock<Option<(bool, Option<String>)>>,
}

/// Mood / genre filter chip at the top of Home.
#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Chip {
    pub title: String,
    pub params: Option<String>,
    pub selected: bool,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct HomeFeed {
    pub sections: Vec<Section>,
    pub chips: Vec<Chip>,
    /// Signed-in account name when the feed is personalized.
    pub account: Option<String>,
    /// Token for the next page (infinite scroll); None at the end of the feed.
    pub continuation: Option<String>,
}

/// One continuation page of the Home feed.
#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct HomePage {
    pub sections: Vec<Section>,
    pub continuation: Option<String>,
}

/// Next-page token of a feed continuation response (the section list's own, not a shelf's).
fn page_token(v: &Value) -> Option<String> {
    find_first(v, "sectionListContinuation").and_then(continuation_token).or_else(|| continuation_token(v))
}

fn chips_of(v: &Value) -> Vec<Chip> {
    let mut all = vec![];
    find_all(v, "chipCloudChipRenderer", &mut all);
    all.iter()
        .map(|c| Chip {
            title: text(c.get("text")),
            params: find_first(c.get("navigationEndpoint").unwrap_or(&Value::Null), "params").and_then(Value::as_str).map(String::from),
            selected: c.get("isSelected").and_then(Value::as_bool).unwrap_or(false),
        })
        .filter(|c| !c.title.is_empty())
        .collect()
}

pub fn web_remix_context() -> Value {
    json!({
        "client": { "clientName": "WEB_REMIX", "clientVersion": WEB_REMIX_VERSION, "hl": "en", "gl": "US" },
        "user": {}
    })
}

impl InnerTube {
    pub fn new(net: Arc<Net>, auth: Arc<Auth>) -> Self {
        Self { net, auth, visitor: Default::default(), account: Default::default() }
    }

    async fn post(&self, endpoint: &str, body: Value, query: &str) -> Result<Value> {
        let signed = self.auth.status().signed_in;
        let vis = self.visitor.read().as_ref().filter(|(s, _)| *s == signed).map(|(_, v)| v.clone());
        let v = self.post_raw(endpoint, body, query, vis).await?;
        if let Some(nv) = v.pointer("/responseContext/visitorData").and_then(Value::as_str) {
            let mut g = self.visitor.write();
            if g.as_ref().is_none_or(|(s, _)| *s != signed) {
                *g = Some((signed, nv.to_string()));
            }
        }
        Ok(v)
    }

    async fn post_raw(&self, endpoint: &str, mut body: Value, query: &str, visitor: Option<String>) -> Result<Value> {
        body["context"] = web_remix_context();
        if let Some(vd) = &visitor {
            body["context"]["client"]["visitorData"] = json!(vd);
        }
        let url = format!("{ORIGIN}/youtubei/v1/{endpoint}?prettyPrint=false{query}");
        let mut auth_headers = self.auth.headers().await;
        if let Some(vd) = visitor {
            auth_headers.push(("X-Goog-Visitor-Id".into(), vd));
        }
        let build = |c: &reqwest::Client| {
            let mut rb = c
                .post(&url)
                .header("User-Agent", BROWSER_UA)
                .header("Origin", ORIGIN)
                .header("Referer", format!("{ORIGIN}/"))
                .header("X-Origin", ORIGIN)
                .header("Accept-Language", "en-US,en;q=0.9")
                .header("X-YouTube-Client-Name", "67")
                .header("X-YouTube-Client-Version", WEB_REMIX_VERSION)
                .timeout(Duration::from_secs(25))
                .json(&body);
            for (k, v) in &auth_headers {
                rb = rb.header(k.as_str(), v.as_str());
            }
            rb
        };
        if endpoint != "browse" && endpoint != "next" {
            let res = self.net.send(&build).await?;
            return Self::read_json(endpoint, res).await;
        }
        // Some proxy exits can stream audio but get empty browse pages (seen on an EU exit):
        // try the profile that last returned content, then the others, and remember the winner.
        let order = self.net.meta_order();
        let mut last_err: Option<anyhow::Error> = None;
        let mut empty: Option<Value> = None;
        for (i, p) in order.iter().enumerate() {
            let client = self.net.client_for(p);
            let mut sent = build(&client).send().await;
            if i == 0 {
                if let Err(e) = &sent {
                    if !(e.is_connect() || e.is_timeout()) || order.len() == 1 {
                        tokio::time::sleep(Duration::from_millis(400)).await;
                        sent = build(&client).send().await;
                    }
                }
            }
            let res = match sent {
                Ok(r) => r,
                Err(e) => {
                    tracing::warn!("innertube {endpoint} via {} failed: {e}", p.name);
                    last_err = Some(anyhow!("Network error via {}: {e}", p.name));
                    continue;
                }
            };
            match Self::read_json(endpoint, res).await {
                Ok(v) if has_content(&v) => {
                    if i > 0 {
                        tracing::info!("innertube {endpoint}: {} returned content, using it for browsing", p.name);
                    }
                    self.net.set_meta_pref(&p.id);
                    return Ok(v);
                }
                Ok(v) => {
                    tracing::warn!("innertube {endpoint} via {} returned no content", p.name);
                    empty.get_or_insert(v);
                }
                Err(e) => last_err = Some(e),
            }
        }
        if let Some(v) = empty {
            return Ok(v);
        }
        Err(last_err.unwrap_or_else(|| anyhow!("YouTube Music is unreachable through every proxy")))
    }

    async fn read_json(endpoint: &str, res: reqwest::Response) -> Result<Value> {
        let status = res.status();
        if !status.is_success() {
            let t = res.text().await.unwrap_or_default();
            tracing::warn!("innertube {endpoint} HTTP {status}: {}", t.chars().take(300).collect::<String>());
            if status.as_u16() == 401 || status.as_u16() == 403 {
                return Err(anyhow!("YouTube refused the request (HTTP {status}). Try signing in again or switch proxy."));
            }
            return Err(anyhow!("YouTube Music returned HTTP {status}"));
        }
        Ok(res.json::<Value>().await?)
    }

    pub async fn search(&self, query: &str, filter: Option<&str>) -> Result<Vec<Section>> {
        let params = match filter.unwrap_or("") {
            "songs" => Some("EgWKAQIIAWoKEAkQBRAKEAMQBA=="),
            "videos" => Some("EgWKAQIQAWoKEAkQChAFEAMQBA=="),
            "albums" => Some("EgWKAQIYAWoKEAkQChAFEAMQBA=="),
            "artists" => Some("EgWKAQIgAWoKEAkQChAFEAMQBA=="),
            "playlists" => Some("EgeKAQQoAEABagoQAxAEEAoQCRAF"),
            _ => None,
        };
        let mut body = json!({ "query": query });
        if let Some(p) = params {
            body["params"] = json!(p);
        }
        let v = self.post("search", body, "").await?;
        Ok(sections_of(&v))
    }

    pub async fn suggestions(&self, query: &str) -> Result<Vec<String>> {
        let v = self.post("music/get_search_suggestions", json!({ "input": query }), "").await?;
        let mut all = vec![];
        find_all(&v, "searchSuggestionRenderer", &mut all);
        Ok(all.iter().map(|s| text(s.get("suggestion"))).filter(|s| !s.is_empty()).take(8).collect())
    }

    async fn browse(&self, browse_id: &str) -> Result<Value> {
        self.post("browse", json!({ "browseId": browse_id }), "").await
    }

    async fn browse_continuation(&self, token: &str) -> Result<Value> {
        let enc = urlencoding::encode(token);
        self.post("browse", json!({ "continuation": token }), &format!("&ctoken={enc}&continuation={enc}&type=next")).await
    }

    pub async fn home(&self) -> Result<Vec<Section>> {
        Ok(self.home_feed(None).await?.sections)
    }

    /// Next page of the Home feed (YouTube order kept; shelf titles as YouTube sends them).
    pub async fn home_more(&self, token: &str) -> Result<HomePage> {
        let c = self.browse_continuation(token).await?;
        let next = page_token(&c).filter(|t| t != token);
        Ok(HomePage { sections: sections_of(&c), continuation: next })
    }

    /// Signed-in account name, cached per auth state.
    async fn cached_account(&self) -> Option<String> {
        let signed = self.auth.status().signed_in;
        if !signed {
            return None;
        }
        if let Some((s, n)) = self.account.read().clone() {
            if s == signed {
                return n;
            }
        }
        let n = self.account_name().await.ok().flatten();
        *self.account.write() = Some((signed, n.clone()));
        n
    }

    /// FEmusic_home (personalized when signed in) with continuations and the mood chips.
    pub async fn home_feed(&self, params: Option<&str>) -> Result<HomeFeed> {
        let mut body = json!({ "browseId": "FEmusic_home" });
        if let Some(p) = params.filter(|p| !p.is_empty()) {
            body["params"] = json!(p);
        }
        let v = self.post("browse", body, "").await?;
        let chips = chips_of(&v);
        let out = sections_of(&v);
        // First page only: the rest streams in via home_more() as the user scrolls.
        let list = find_first(&v, "sectionListRenderer");
        let continuation = list.and_then(|s| s.get("continuations")).and_then(continuation_token).or_else(|| list.and_then(continuation_token));
        let account = self.cached_account().await;
        tracing::info!(
            "home ({}) {} shelves: {} | chips: {}",
            account.as_deref().unwrap_or("signed out"),
            out.len(),
            out.iter().map(|s| s.title.as_str()).collect::<Vec<_>>().join(" / "),
            chips.iter().map(|c| c.title.as_str()).collect::<Vec<_>>().join(", ")
        );
        Ok(HomeFeed { sections: out, chips, account, continuation })
    }

    /// Explore tab: new releases, charts, moods (one request, no continuations).
    pub async fn explore(&self) -> Result<Vec<Section>> {
        let v = self.browse("FEmusic_explore").await?;
        Ok(sections_of(&v))
    }

    /// Other top-level feeds: charts (FEmusic_charts), moods & genres (FEmusic_moods_and_genres), new releases.
    pub async fn feed(&self, browse_id: &str) -> Result<Vec<Section>> {
        let v = self.browse(browse_id).await?;
        Ok(sections_of(&v))
    }

    async fn collection(&self, browse_id: &str, kind: &str) -> Result<Collection> {
        let v = self.browse(browse_id).await?;
        let mut c = Collection { id: browse_id.to_string(), kind: kind.into(), ..Default::default() };
        collection_header(&v, &mut c);
        // Tracks live in the secondary column (new layout) or the main shelf.
        let shelf = at(&v, &["contents", "twoColumnBrowseResultsRenderer", "secondaryContents"])
            .and_then(|s| find_first(s, "musicPlaylistShelfRenderer").or_else(|| find_first(s, "musicShelfRenderer")))
            .or_else(|| find_first(&v, "musicPlaylistShelfRenderer"))
            .or_else(|| find_first(&v, "musicShelfRenderer"));
        if let Some(shelf) = shelf {
            c.tracks = items_of(shelf.get("contents"));
            let mut token = continuation_token(shelf);
            let mut pages = 0;
            while let Some(t) = token.take() {
                pages += 1;
                if pages > 10 {
                    break;
                }
                match self.browse_continuation(&t).await {
                    Ok(cv) => {
                        let mut more = vec![];
                        let mut lists = vec![];
                        find_all(&cv, "continuationItems", &mut lists);
                        find_all(&cv, "contents", &mut lists);
                        for l in lists {
                            more.extend(items_of(Some(l)));
                        }
                        if more.is_empty() {
                            break;
                        }
                        c.tracks.extend(more);
                        token = continuation_token(&cv);
                    }
                    Err(e) => {
                        tracing::warn!("playlist continuation failed: {e}");
                        break;
                    }
                }
            }
        }
        c.tracks.retain(|t| t.video_id.is_some());
        if kind == "album" {
            c.playlist_id = find_first(&v, "audioPlaylistId").and_then(Value::as_str).map(String::from);
            let album_artists: Vec<Ref> = find_first(&v, "musicResponsiveHeaderRenderer")
                .map(|h| {
                    let mut tmp = Item::default();
                    meta_from_runs(&runs(h.get("straplineTextOne")), &mut tmp);
                    if tmp.artists.is_empty() {
                        let n = text(h.get("straplineTextOne"));
                        if !n.is_empty() {
                            tmp.artists.push(Ref { name: n, id: None });
                        }
                    }
                    tmp.artists
                })
                .unwrap_or_default();
            for t in c.tracks.iter_mut() {
                if t.thumbnail.is_none() {
                    t.thumbnail = c.thumbnail.clone();
                }
                if t.artists.is_empty() {
                    t.artists = album_artists.clone();
                }
                if t.album.is_none() {
                    t.album = Some(Ref { name: c.title.clone(), id: Some(browse_id.to_string()) });
                }
            }
        } else {
            c.playlist_id = Some(browse_id.trim_start_matches("VL").to_string());
        }
        Ok(c)
    }

    pub async fn album(&self, browse_id: &str) -> Result<Collection> {
        self.collection(browse_id, "album").await
    }

    pub async fn playlist(&self, id: &str) -> Result<Collection> {
        let bid = if id.starts_with("VL") || id.starts_with("FE") { id.to_string() } else { format!("VL{id}") };
        self.collection(&bid, "playlist").await
    }

    pub async fn artist(&self, browse_id: &str) -> Result<ArtistPage> {
        let v = self.browse(browse_id).await?;
        let header = find_first(&v, "musicImmersiveHeaderRenderer")
            .or_else(|| find_first(&v, "musicVisualHeaderRenderer"))
            .or_else(|| find_first(&v, "musicResponsiveHeaderRenderer"));
        let mut page = ArtistPage { id: browse_id.to_string(), sections: sections_of(&v), ..Default::default() };
        if let Some(h) = header {
            page.name = text(h.get("title"));
            page.description = text(h.get("description"));
            page.thumbnail = thumb(h.get("thumbnail").or_else(|| h.get("foregroundThumbnail")));
        }
        for s in page.sections.iter_mut() {
            for it in s.items.iter_mut() {
                if it.video_id.is_some() && it.artists.is_empty() && !page.name.is_empty() {
                    it.artists.push(Ref { name: page.name.clone(), id: Some(browse_id.to_string()) });
                }
            }
        }
        Ok(page)
    }

    /// Up-next / radio queue for autoplay.
    pub async fn next(&self, video_id: &str, playlist_id: Option<&str>) -> Result<Vec<Item>> {
        let pl = playlist_id.map(String::from).unwrap_or_else(|| format!("RDAMVM{video_id}"));
        let mut body = json!({
            "videoId": video_id,
            "playlistId": pl,
            "isAudioOnly": true,
            "enablePersistentPlaylistPanel": true,
            "tunerSettingValue": "AUTOMIX_SETTING_NORMAL",
        });
        // A mix / radio playlist can be started without a seed track.
        if video_id.is_empty() {
            body.as_object_mut().map(|o| o.remove("videoId"));
        }
        let v = self.post("next", body, "").await?;
        let mut panels = vec![];
        find_all(&v, "playlistPanelVideoRenderer", &mut panels);
        let mut seen = std::collections::HashSet::new();
        Ok(panels
            .into_iter()
            .filter_map(parse_panel)
            .filter(|i| seen.insert(i.video_id.clone()))
            .collect())
    }

    /// Audio-only song (ATV) counterpart of a music video, from the watch panel's song/video switch.
    pub async fn counterpart(&self, video_id: &str) -> Result<Option<String>> {
        let v = self.post("next", json!({ "videoId": video_id, "isAudioOnly": true }), "").await?;
        let mut ws = vec![];
        find_all(&v, "playlistPanelVideoWrapperRenderer", &mut ws);
        for w in &ws {
            let primary = find_first(w.get("primaryRenderer").unwrap_or(&Value::Null), "videoId").and_then(Value::as_str);
            let alt = w.get("counterpart").and_then(|c| find_first(c, "playlistPanelVideoRenderer")).and_then(|p| p.get("videoId")).and_then(Value::as_str);
            if let Some(a) = alt {
                if primary == Some(video_id) || ws.len() == 1 {
                    if a != video_id {
                        return Ok(Some(a.to_string()));
                    }
                }
            }
        }
        Ok(None)
    }

    /// Best Songs-search match for title + artist (duration within 5 s when known).
    pub async fn song_match(&self, title: &str, artist: &str, duration: Option<u32>, exclude: &str) -> Result<Option<String>> {
        let q = format!("{title} {artist}");
        let secs = self.search(q.trim(), Some("songs")).await?;
        let norm = |s: &str| s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
        let base = |s: &str| norm(s.split(|c| c == '(' || c == '[' || c == '-').next().unwrap_or(s));
        let (t0, a0) = (base(title), norm(artist));
        let mut best: Option<(i32, String)> = None;
        for it in secs.iter().flat_map(|s| s.items.iter()) {
            let Some(id) = it.video_id.as_deref() else { continue };
            if id == exclude || (it.kind != "song" && it.kind != "video") {
                continue;
            }
            let t = base(&it.title);
            let mut score = 0i32;
            if !t0.is_empty() && (t == t0 || t.contains(&t0) || t0.contains(&t)) { score += 3; }
            let arts = norm(&it.artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(" "));
            if !a0.is_empty() && (arts.contains(&a0) || a0.contains(&arts) && !arts.is_empty()) { score += 2; }
            match (duration, it.duration) {
                (Some(d), Some(x)) if (i64::from(d) - i64::from(x)).abs() <= 5 => score += 3,
                (Some(_), Some(_)) => score -= 3,
                _ => {}
            }
            if it.kind == "song" { score += 1; }
            if score >= 5 && best.as_ref().is_none_or(|b| score > b.0) {
                best = Some((score, id.to_string()));
            }
        }
        Ok(best.map(|b| b.1))
    }

    /// YouTube Music's own (unsynced) lyrics: next -> lyrics tab browseId (MPLY...) -> browse.
    pub async fn lyrics(&self, video_id: &str) -> Result<Option<String>> {
        let v = self.post("next", json!({ "videoId": video_id, "isAudioOnly": true }), "").await?;
        let mut ids = vec![];
        find_all(&v, "browseId", &mut ids);
        let Some(id) = ids.iter().filter_map(|x| x.as_str()).find(|s| s.starts_with("MPLY")).map(str::to_string) else {
            return Ok(None);
        };
        let b = self.browse(&id).await?;
        Ok(find_first(&b, "musicDescriptionShelfRenderer").map(|d| text(d.get("description"))).filter(|s| !s.trim().is_empty()))
    }

    /// Display name of the signed-in account (None when signed out).
    pub async fn account_name(&self) -> Result<Option<String>> {
        let v = self.post("account/account_menu", json!({}), "").await?;
        Ok(find_first(&v, "accountName").map(|n| text(Some(n))).filter(|s| !s.is_empty()))
    }

    pub async fn liked_songs(&self) -> Result<Collection> {
        let mut c = self.collection("FEmusic_liked_videos", "playlist").await?;
        if c.title.is_empty() {
            c.title = "Liked songs".into();
        }
        c.playlist_id = Some("LM".into());
        Ok(c)
    }

    pub async fn library_playlists(&self) -> Result<Vec<Item>> {
        let v = self.browse("FEmusic_liked_playlists").await?;
        Ok(sections_of(&v)
            .into_iter()
            .flat_map(|s| s.items)
            .filter(|i| i.kind == "playlist")
            .collect())
    }

    /// Raw browse request (charts, moods & genres): `body` holds browseId / params / formData; returns the JSON response.
    pub async fn browse_json(&self, body: Value) -> Result<Value> {
        self.post("browse", body, "").await
    }

    pub async fn rate(&self, video_id: &str, like: bool) -> Result<()> {
        let ep = if like { "like/like" } else { "like/removelike" };
        self.post(ep, json!({ "target": { "videoId": video_id } }), "").await?;
        Ok(())
    }

    pub async fn dislike(&self, video_id: &str, on: bool) -> Result<()> {
        let ep = if on { "like/dislike" } else { "like/removelike" };
        self.post(ep, json!({ "target": { "videoId": video_id } }), "").await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations() {
        assert_eq!(parse_duration("3:21"), Some(201));
        assert_eq!(parse_duration("1:02:03"), Some(3723));
        assert_eq!(parse_duration("abc"), None);
        assert_eq!(parse_duration("2025"), None);
    }

    #[test]
    fn upscale_google() {
        let u = upscale("https://lh3.googleusercontent.com/abc=w60-h60-l90-rj", 544);
        assert!(u.ends_with("=w544-h544-l90-rj"));
        assert_eq!(upscale("https://i.ytimg.com/vi/x/hq.jpg", 544), "https://i.ytimg.com/vi/x/hq.jpg");
    }

    #[test]
    fn parses_song_row() {
        let v = json!({
          "flexColumns": [
            {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "Song A",
              "navigationEndpoint": {"watchEndpoint": {"videoId": "abcdefghijk"}}}]}}},
            {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [
              {"text": "Artist X", "navigationEndpoint": {"browseEndpoint": {"browseId": "UC1",
                 "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_ARTIST"}}}}},
              {"text": " • "},
              {"text": "Album Y", "navigationEndpoint": {"browseEndpoint": {"browseId": "MPREb_1",
                 "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_ALBUM"}}}}},
              {"text": " • "}, {"text": "3:05"}]}}}
          ],
          "thumbnail": {"musicThumbnailRenderer": {"thumbnail": {"thumbnails": [{"url": "https://i.ytimg.com/a.jpg"}]}}}
        });
        let it = parse_responsive(&v).expect("item");
        assert_eq!(it.video_id.as_deref(), Some("abcdefghijk"));
        assert_eq!(it.kind, "song");
        assert_eq!(it.artists[0].name, "Artist X");
        assert_eq!(it.album.as_ref().map(|a| a.name.as_str()), Some("Album Y"));
        assert_eq!(it.duration, Some(185));
    }

    #[test]
    fn garbage_does_not_panic() {
        let mut out = vec![];
        collect_sections(&json!({"musicShelfRenderer": {"contents": [1, "x", null, {"musicResponsiveListItemRenderer": {}}]}}), &mut out);
        assert!(out[0].items.is_empty());
        assert!(parse_two_row(&json!({})).is_none());
        assert!(parse_panel(&json!({"videoId": 5})).is_none());
    }

    #[tokio::test]
    #[ignore]
    async fn live_search_through_proxy() {
        let mut s = crate::settings::Settings::default();
        crate::net::merge_profiles(&mut s, crate::net::default_profiles());
        let st = Arc::new(parking_lot::RwLock::new(s));
        let net = Arc::new(Net::new(st.clone()));
        let auth = Arc::new(Auth::new(net.clone(), st));
        let yt = InnerTube::new(net, auth);
        let r = yt.search("Shadmehr Aghili", Some("songs")).await.expect("search");
        assert!(r.iter().any(|s| !s.items.is_empty()));
    }
}
