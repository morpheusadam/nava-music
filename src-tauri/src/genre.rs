//! Genre (style) of a song, used to group Favourites.
//!
//! Order: manual choice > title/script hints (instrumental, soundtrack, lo-fi, Kurdish, Persian) > the iTunes
//! Search API (free, no key; ~20 calls a minute, so lookups run slowly in the background and are cached forever).
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use tauri::{AppHandle, Emitter, State};

use crate::innertube::Item;
use crate::state::AppState;

/// Bucket id + label, in display order.
pub const GENRES: &[(&str, &str)] = &[
    ("rap", "Rap & Hip-Hop"),
    ("pop", "Pop"),
    ("rock", "Rock"),
    ("metal", "Metal"),
    ("electronic", "Electronic & Dance"),
    ("rnb", "R&B & Soul"),
    ("classical", "Classical"),
    ("instrumental", "Instrumental (no vocals)"),
    ("soundtrack", "Soundtrack"),
    ("jazz", "Jazz & Blues"),
    ("chill", "Chill & Lo-fi"),
    ("latin", "Latin & Spanish"),
    ("folk", "Folk & Country"),
    ("persian", "Persian"),
    ("kurdish", "Kurdish"),
    ("other", "Other"),
];

pub fn valid(g: &str) -> bool {
    GENRES.iter().any(|(id, _)| *id == g)
}

fn has_any(s: &str, words: &[&str]) -> bool {
    words.iter().any(|w| s.contains(w))
}

/// Sorani-only letters (ڕ ڵ ۆ ێ ە) mark Kurdish; any other Arabic-script text is taken as Persian.
pub fn script_hint(s: &str) -> Option<&'static str> {
    if s.chars().any(|c| matches!(c as u32, 0x0695 | 0x06B5 | 0x06C6 | 0x06CE | 0x06D5)) {
        return Some("kurdish");
    }
    crate::history::is_persian(s).then_some("persian")
}

/// Fast local guess from the title and artist (no network).
pub fn heuristic(item: &Item) -> Option<&'static str> {
    let artist = item.artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(" ");
    let t = format!("{} {}", item.title, artist).to_lowercase();
    if has_any(&t, &["instrumental", "no vocals", "karaoke", "piano cover", "piano version", "type beat", "(beat)"]) {
        return Some("instrumental");
    }
    if has_any(&t, &[" ost", "(ost", "soundtrack", "original score", "from the motion picture", "theme from", "main theme", "film score"]) {
        return Some("soundtrack");
    }
    if has_any(&t, &["lofi", "lo-fi", "lo fi"]) {
        return Some("chill");
    }
    if has_any(&t, &["kurdish", "kurdî", "kurdi "]) {
        return Some("kurdish");
    }
    script_hint(&t)
}

/// iTunes primaryGenreName -> bucket.
pub fn map_itunes(name: &str) -> &'static str {
    let n = name.to_lowercase();
    if has_any(&n, &["hip-hop", "hip hop", "rap"]) {
        "rap"
    } else if has_any(&n, &["soundtrack", "film", "tv", "video game", "musical", "anime"]) {
        "soundtrack"
    } else if has_any(&n, &["classical", "opera", "orchestral", "baroque", "romantic era"]) {
        "classical"
    } else if n.contains("instrumental") {
        "instrumental"
    } else if n.contains("metal") {
        "metal"
    } else if has_any(&n, &["rock", "alternative", "punk", "grunge", "indie"]) {
        "rock"
    } else if has_any(&n, &["electronic", "dance", "house", "techno", "trance", "edm", "dubstep", "drum", "electronica"]) {
        "electronic"
    } else if has_any(&n, &["r&b", "soul", "funk", "motown"]) {
        "rnb"
    } else if has_any(&n, &["jazz", "blues"]) {
        "jazz"
    } else if has_any(&n, &["new age", "ambient", "easy listening", "lo-fi", "chill", "meditation", "relaxation"]) {
        "chill"
    } else if has_any(&n, &["latin", "reggaeton", "salsa", "bachata", "urbano", "flamenco", "spanish"]) {
        "latin"
    } else if has_any(&n, &["country", "folk", "singer/songwriter", "americana", "bluegrass"]) {
        "folk"
    } else if n.contains("pop") {
        "pop"
    } else if has_any(&n, &["persian", "iran"]) {
        "persian"
    } else if n.contains("kurd") {
        "kurdish"
    } else {
        "other"
    }
}

fn clean_title(t: &str) -> String {
    let cut = t.find(['(', '[', '|']).unwrap_or(t.len());
    t[..cut].replace(" - ", " ").trim().to_string()
}

async fn itunes(st: &AppState, params: &[(&str, &str)]) -> Option<Vec<Value>> {
    let url = reqwest::Url::parse_with_params("https://itunes.apple.com/search", params).ok()?;
    let res = st.net.client().get(url).timeout(Duration::from_secs(15)).send().await.ok()?;
    if !res.status().is_success() {
        tracing::warn!("genre lookup HTTP {}", res.status());
        return None;
    }
    let v: Value = res.json().await.ok()?;
    v.get("results").and_then(Value::as_array).cloned()
}

/// Most common bucket among the results whose artist matches; ties go to the first result.
fn vote(results: &[Value], artist: &str) -> Option<&'static str> {
    let a = artist.to_lowercase();
    let mut order: Vec<&'static str> = vec![];
    let mut count: HashMap<&'static str, usize> = HashMap::new();
    for r in results {
        let ra = r.get("artistName").and_then(Value::as_str).unwrap_or("").to_lowercase();
        if !a.is_empty() && !(ra.contains(&a) || a.contains(&ra)) {
            continue;
        }
        let Some(g) = r.get("primaryGenreName").and_then(Value::as_str) else { continue };
        let b = map_itunes(g);
        if !order.contains(&b) {
            order.push(b);
        }
        *count.entry(b).or_default() += 1;
    }
    let best = count.values().copied().max()?;
    order.into_iter().find(|b| count[b] == best)
}

async fn artist_genre(st: &AppState, artist: &str) -> Option<&'static str> {
    let key = format!("artist_genre:{}", artist.to_lowercase());
    if let Some(g) = st.library.meta_get(&key) {
        return GENRES.iter().find(|(id, _)| *id == g).map(|(id, _)| *id);
    }
    let r = itunes(st, &[("term", artist), ("entity", "musicArtist"), ("limit", "1")]).await?;
    let g = map_itunes(r.first()?.get("primaryGenreName")?.as_str()?);
    st.library.meta_set(&key, g);
    Some(g)
}

/// Network lookup. `None` = the service did not answer (try again later); `Some("other")` = no match.
async fn lookup(st: &AppState, item: &Item) -> Option<&'static str> {
    let artist = item.artists.first().map(|a| a.name.clone()).unwrap_or_default();
    let term = format!("{} {}", artist, clean_title(&item.title));
    let r = itunes(st, &[("term", term.trim()), ("entity", "song"), ("limit", "6")]).await?;
    let g = vote(&r, &artist);
    // A hit single often sits on a film album: trust the artist's own genre then.
    if matches!(g, Some("soundtrack") | None) && !artist.is_empty() {
        tokio::time::sleep(Duration::from_millis(3200)).await;
        if let Some(ag) = artist_genre(st, &artist).await {
            if ag != "other" && (g.is_none() || ag != "soundtrack") {
                return Some(ag);
            }
        }
    }
    Some(g.unwrap_or("other"))
}

static RUNNING: AtomicBool = AtomicBool::new(false);

/// Genres of the given songs that are known now (cached or guessed locally). Unknown ones are looked up in
/// the background; `genres-updated` fires as they arrive.
pub fn known_or_queue(app: &AppHandle, st: &Arc<AppState>, items: &[Item]) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let mut todo = vec![];
    for it in items {
        let Some(id) = it.video_id.clone() else { continue };
        if let Some((g, _)) = st.library.genre_of(&id) {
            out.insert(id, g);
        } else if let Some(g) = heuristic(it) {
            st.library.set_genre(&id, g, "hint");
            out.insert(id, g.to_string());
        } else if it.kind == "local" || crate::library::is_local(&id) {
            out.insert(id, "other".into());
        } else {
            todo.push(it.clone());
        }
    }
    if !todo.is_empty() && !RUNNING.swap(true, Ordering::SeqCst) {
        let (app, st) = (app.clone(), st.clone());
        tauri::async_runtime::spawn(async move {
            let mut done = 0usize;
            for it in todo {
                let id = it.video_id.clone().unwrap_or_default();
                if st.library.genre_of(&id).is_some() {
                    continue;
                }
                match lookup(&st, &it).await {
                    Some(g) => {
                        st.library.set_genre(&id, g, "itunes");
                        done += 1;
                        if done % 4 == 0 {
                            let _ = app.emit("genres-updated", done);
                        }
                    }
                    None => tokio::time::sleep(Duration::from_secs(20)).await,
                }
                tokio::time::sleep(Duration::from_millis(3200)).await;
            }
            RUNNING.store(false, Ordering::SeqCst);
            let _ = app.emit("genres-updated", done);
        });
    }
    out
}

type S<'a> = State<'a, Arc<AppState>>;

#[tauri::command]
pub fn favorite_genres(app: AppHandle, st: S<'_>) -> HashMap<String, String> {
    let favs = st.library.favorites();
    known_or_queue(&app, st.inner(), &favs)
}

#[tauri::command]
pub fn genre_set(st: S<'_>, video_id: String, genre: String) -> Result<(), String> {
    if !valid(&genre) {
        return Err("unknown genre".into());
    }
    st.library.set_genre(&video_id, &genre, "manual");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::innertube::Ref;

    fn song(t: &str, a: &str) -> Item {
        Item { kind: "song".into(), title: t.into(), video_id: Some("x".into()), artists: vec![Ref { name: a.into(), id: None }], ..Default::default() }
    }

    #[test]
    fn hints() {
        assert_eq!(heuristic(&song("Lose Yourself (Instrumental)", "Eminem")), Some("instrumental"));
        assert_eq!(heuristic(&song("Time (From Inception OST)", "Hans Zimmer")), Some("soundtrack"));
        assert_eq!(heuristic(&song("lofi beats to study", "Lofi Girl")), Some("chill"));
        assert_eq!(heuristic(&song("دڵم", "Zakaria")), Some("kurdish"));
        assert_eq!(heuristic(&song("گل پامچال", "Googoosh")), Some("persian"));
        assert_eq!(heuristic(&song("Shape of You", "Ed Sheeran")), None);
    }

    #[test]
    fn itunes_map() {
        assert_eq!(map_itunes("Hip-Hop/Rap"), "rap");
        assert_eq!(map_itunes("K-Pop"), "pop");
        assert_eq!(map_itunes("R&B/Soul"), "rnb");
        assert_eq!(map_itunes("Soundtrack"), "soundtrack");
        assert_eq!(map_itunes("Alternative"), "rock");
        assert_eq!(map_itunes("Música Mexicana"), "other");
        assert_eq!(map_itunes("Latin"), "latin");
    }

    #[test]
    fn votes() {
        let r: Vec<Value> = serde_json::from_str(r#"[{"artistName":"Eminem","primaryGenreName":"Soundtrack"},
            {"artistName":"Eminem","primaryGenreName":"Hip-Hop/Rap"},{"artistName":"Eminem","primaryGenreName":"Hip-Hop/Rap"},
            {"artistName":"Someone Else","primaryGenreName":"Pop"}]"#).unwrap();
        assert_eq!(vote(&r, "Eminem"), Some("rap"));
        assert_eq!(vote(&r, "Nobody"), None);
    }
}
