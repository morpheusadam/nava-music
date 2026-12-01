//! Playlist import (Spotify exports -> YouTube Music matches): parsers + matcher.
//! Sources: Nava Spicetify export (JSON), Exportify CSV, public Spotify playlist embed page.
//! No login and no API key; only public data is read.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Emitter};

use crate::innertube::Item;
use crate::state::AppState;

static CANCEL: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct SrcTrack {
    pub title: String,
    pub artists: Vec<String>,
    pub album: String,
    pub duration_ms: Option<u64>,
    pub isrc: Option<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SrcList {
    pub name: String,
    pub tracks: Vec<SrcTrack>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Cand {
    pub item: Item,
    /// 0..=100
    pub confidence: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchResult {
    pub index: usize,
    /// Best first (at most 3).
    pub candidates: Vec<Cand>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Progress {
    pub done: usize,
    pub total: usize,
}

// ---------- parsers ----------

/// RFC-4180-ish CSV: quoted fields, doubled quotes, commas/newlines inside quotes, CRLF, BOM.
pub fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut rows: Vec<Vec<String>> = vec![];
    let mut row: Vec<String> = vec![];
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    field.push('"');
                    chars.next();
                } else {
                    quoted = false;
                }
            } else {
                field.push(c);
            }
        } else {
            match c {
                '"' if field.is_empty() => quoted = true,
                ',' => row.push(std::mem::take(&mut field)),
                '\r' => {}
                '\n' => {
                    row.push(std::mem::take(&mut field));
                    rows.push(std::mem::take(&mut row));
                }
                _ => field.push(c),
            }
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows.retain(|r| !(r.len() == 1 && r[0].trim().is_empty()));
    rows
}

fn split_artists(s: &str) -> Vec<String> {
    s.split(|c| c == ';' || c == ',' || c == '\u{a0}')
        .map(|a| a.trim().to_string())
        .filter(|a| !a.is_empty())
        .collect()
}

/// Exportify (and similar) CSV -> tracks. Columns are found by header name.
pub fn tracks_from_csv(text: &str) -> Result<Vec<SrcTrack>, String> {
    let rows = parse_csv(text);
    let Some(head) = rows.first() else { return Err("The CSV file is empty.".into()) };
    let find = |names: &[&str]| head.iter().position(|h| names.iter().any(|n| h.trim().to_lowercase() == *n));
    let ti = find(&["track name", "title", "track", "name", "song"]).ok_or("No 'Track Name' column found - is this an Exportify CSV?")?;
    let ai = find(&["artist name(s)", "artist names", "artist name", "artists", "artist"]);
    let bi = find(&["album name", "album"]);
    let di = find(&["duration (ms)", "duration_ms", "duration"]);
    let ci = find(&["isrc"]);
    let get = |r: &Vec<String>, i: Option<usize>| i.and_then(|i| r.get(i)).map(|s| s.trim().to_string()).unwrap_or_default();
    let mut out = vec![];
    for r in rows.iter().skip(1) {
        let title = get(r, Some(ti));
        if title.is_empty() {
            continue;
        }
        out.push(SrcTrack {
            title,
            artists: split_artists(&get(r, ai)),
            album: get(r, bi),
            duration_ms: get(r, di).parse::<u64>().ok(),
            isrc: Some(get(r, ci)).filter(|s| !s.is_empty()),
        });
    }
    if out.is_empty() {
        return Err("No tracks found in the CSV.".into());
    }
    Ok(out)
}

/// Nava Spicetify export: {source:"spotify", name, tracks:[{title, artists[], album, durationMs, isrc?}]}.
pub fn list_from_json(text: &str) -> Result<SrcList, String> {
    let v: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| "This file is not valid JSON.".to_string())?;
    let name = v.get("name").and_then(Value::as_str).unwrap_or("Imported playlist").to_string();
    let arr = v.get("tracks").and_then(Value::as_array).ok_or("No 'tracks' list in this file.")?;
    let tracks: Vec<SrcTrack> = arr.iter().filter_map(|t| serde_json::from_value::<SrcTrack>(t.clone()).ok()).filter(|t| !t.title.trim().is_empty()).collect();
    if tracks.is_empty() {
        return Err("No tracks found in the file.".into());
    }
    Ok(SrcList { name, tracks })
}

/// `https://open.spotify.com/playlist/<id>?...` (also /embed/playlist/, intl-xx/, spotify:playlist:<id>) -> id.
pub fn playlist_id(url: &str) -> Option<String> {
    let re = regex::Regex::new(r"(?:playlist/|spotify:playlist:)([A-Za-z0-9]{10,40})").ok()?;
    re.captures(url).map(|c| c[1].to_string())
}

/// Parses the `__NEXT_DATA__` JSON of the public embed page.
pub fn list_from_embed(html: &str) -> Result<SrcList, String> {
    let re = regex::Regex::new(r#"(?s)<script id="__NEXT_DATA__"[^>]*>(.*?)</script>"#).map_err(|e| e.to_string())?;
    let json = re.captures(html).map(|c| c[1].to_string()).ok_or("Spotify did not return a readable playlist page.")?;
    let v: Value = serde_json::from_str(&json).map_err(|_| "Spotify's playlist data could not be read.".to_string())?;
    let entity = v.pointer("/props/pageProps/state/data/entity").ok_or("This playlist is private or Spotify changed its page.")?;
    let name = entity.get("name").or_else(|| entity.get("title")).and_then(Value::as_str).unwrap_or("Imported playlist").to_string();
    let list = entity.get("trackList").and_then(Value::as_array).ok_or("No track list on the page (private playlist?).")?;
    let tracks: Vec<SrcTrack> = list
        .iter()
        .filter_map(|t| {
            let title = t.get("title")?.as_str()?.trim().to_string();
            if title.is_empty() {
                return None;
            }
            Some(SrcTrack {
                title,
                artists: split_artists(t.get("subtitle").and_then(Value::as_str).unwrap_or("")),
                album: String::new(),
                duration_ms: t.get("duration").and_then(Value::as_u64),
                isrc: None,
            })
        })
        .collect();
    if tracks.is_empty() {
        return Err("The playlist has no readable tracks.".into());
    }
    Ok(SrcList { name, tracks })
}

// ---------- matching ----------

fn norm(s: &str) -> String {
    s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}
/// Title without "(feat...)", "[..]" or " - Remastered" tails.
fn base(s: &str) -> String {
    norm(s.split(|c| c == '(' || c == '[' || c == '-').next().unwrap_or(s))
}

/// Score of one candidate against the source track (max 9) -> confidence 0..=100.
pub fn confidence(src: &SrcTrack, cand: &Item) -> u32 {
    let (t0, t1) = (base(&src.title), base(&cand.title));
    let mut score = 0i32;
    if !t0.is_empty() && (t0 == t1 || t1.contains(&t0) || t0.contains(&t1) && !t1.is_empty()) {
        score += 3;
    }
    let arts = norm(&cand.artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(" "));
    if !arts.is_empty() && src.artists.iter().any(|a| { let a = norm(a); !a.is_empty() && (arts.contains(&a) || a.contains(&arts)) }) {
        score += 2;
    }
    match (src.duration_ms, cand.duration) {
        (Some(d), Some(x)) if (d as i64 / 1000 - i64::from(x)).abs() <= 5 => score += 3,
        (Some(_), Some(_)) => score -= 3,
        _ => {}
    }
    if cand.kind == "song" {
        score += 1;
    }
    (score.max(0) as u32 * 100 / 9).min(100)
}

async fn match_one(st: &AppState, index: usize, src: &SrcTrack) -> MatchResult {
    let q = format!("{} {}", src.title, src.artists.first().map(String::as_str).unwrap_or(""));
    match st.yt.search(q.trim(), Some("songs")).await {
        Ok(secs) => {
            let mut c: Vec<Cand> = secs
                .into_iter()
                .flat_map(|s| s.items)
                .filter(|it| it.video_id.is_some() && (it.kind == "song" || it.kind == "video"))
                .map(|it| Cand { confidence: confidence(src, &it), item: it })
                .filter(|c| c.confidence >= 30)
                .collect();
            c.sort_by(|a, b| b.confidence.cmp(&a.confidence));
            c.truncate(3);
            MatchResult { index, candidates: c, error: None }
        }
        Err(e) => MatchResult { index, candidates: vec![], error: Some(e.to_string()) },
    }
}

/// Matches every track (2 at a time, through the normal proxy lane); emits `import-progress` / `import-result`.
pub async fn run_match(app: AppHandle, st: Arc<AppState>, tracks: Vec<SrcTrack>) -> Vec<MatchResult> {
    CANCEL.store(false, Ordering::SeqCst);
    let total = tracks.len();
    let sem = Arc::new(tokio::sync::Semaphore::new(2));
    let mut set = tokio::task::JoinSet::new();
    for (i, t) in tracks.into_iter().enumerate() {
        let (sem, st) = (sem.clone(), st.clone());
        set.spawn(async move {
            let _p = sem.acquire().await.ok()?;
            if CANCEL.load(Ordering::SeqCst) {
                return None;
            }
            Some(match_one(&st, i, &t).await)
        });
    }
    let mut out = vec![];
    let mut done = 0usize;
    while let Some(r) = set.join_next().await {
        done += 1;
        if let Ok(Some(m)) = r {
            let _ = app.emit("import-result", &m);
            out.push(m);
        }
        let _ = app.emit("import-progress", Progress { done, total });
    }
    out.sort_by_key(|m| m.index);
    out
}

pub fn cancel() {
    CANCEL.store(true, Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::innertube::Ref;

    #[test]
    fn csv_quotes_commas_newlines() {
        let t = "\u{feff}\"Track Name\",\"Artist Name(s)\"\r\n\"Hello, \"\"World\"\"\",\"A;B\"\r\n\"Multi\nline\",C\r\n\r\n";
        let r = parse_csv(t);
        assert_eq!(r.len(), 3);
        assert_eq!(r[1], vec!["Hello, \"World\"", "A;B"]);
        assert_eq!(r[2], vec!["Multi\nline", "C"]);
    }

    #[test]
    fn exportify_columns() {
        let t = "Track URI,Track Name,Album Name,Artist Name(s),Release Date,Duration (ms),Popularity\nspotify:track:1,\"Song, One\",Alb,\"X;Y\",2020,215000,50\n";
        let v = tracks_from_csv(t).unwrap();
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].title, "Song, One");
        assert_eq!(v[0].artists, vec!["X", "Y"]);
        assert_eq!(v[0].album, "Alb");
        assert_eq!(v[0].duration_ms, Some(215000));
        assert!(tracks_from_csv("a,b\n1,2\n").is_err());
        assert!(tracks_from_csv("").is_err());
    }

    #[test]
    fn json_export() {
        let l = list_from_json(r#"{"source":"spotify","name":"Mix","tracks":[{"title":"T","artists":["A"],"album":"B","durationMs":1000,"isrc":"US1"},{"title":""}]}"#).unwrap();
        assert_eq!(l.name, "Mix");
        assert_eq!(l.tracks.len(), 1);
        assert_eq!(l.tracks[0].duration_ms, Some(1000));
        assert!(list_from_json("{}").is_err());
    }

    #[test]
    fn embed_page() {
        let html = r#"<html><script id="__NEXT_DATA__" type="application/json">{"props":{"pageProps":{"state":{"data":{"entity":{"name":"Hits","trackList":[{"title":"Babydoll","subtitle":"Jamie Miller, Other Guy","duration":178822}]}}}}}}</script></html>"#;
        let l = list_from_embed(html).unwrap();
        assert_eq!(l.name, "Hits");
        assert_eq!(l.tracks[0].title, "Babydoll");
        assert_eq!(l.tracks[0].artists, vec!["Jamie Miller", "Other", "Guy"]);
        assert!(list_from_embed("<html></html>").is_err());
    }

    #[test]
    fn ids() {
        assert_eq!(playlist_id("https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M?si=abc").as_deref(), Some("37i9dQZF1DXcBWIGoYBM5M"));
        assert_eq!(playlist_id("https://open.spotify.com/embed/playlist/37i9dQZF1DXcBWIGoYBM5M").as_deref(), Some("37i9dQZF1DXcBWIGoYBM5M"));
        assert_eq!(playlist_id("https://example.com"), None);
    }

    #[test]
    fn scoring() {
        let src = SrcTrack { title: "Babydoll".into(), artists: vec!["Jamie Miller".into()], duration_ms: Some(178822), ..Default::default() };
        let good = Item { kind: "song".into(), title: "Babydoll (Remastered)".into(), artists: vec![Ref { name: "Jamie Miller".into(), id: None }], duration: Some(179), ..Default::default() };
        let bad = Item { kind: "song".into(), title: "Other".into(), artists: vec![Ref { name: "Nobody".into(), id: None }], duration: Some(300), ..Default::default() };
        assert!(confidence(&src, &good) >= 90);
        assert!(confidence(&src, &bad) < 30);
    }
}
