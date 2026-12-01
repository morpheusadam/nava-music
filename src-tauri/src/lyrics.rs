//! Lyrics: LRCLIB synced first (tolerant matching), then YouTube Music's own lyrics, then nothing.
//! Optional Persian translation line per lyric line (keyless Google Translate endpoint), cached.
//!
//! The LRC parser, title/artist cleaning, candidate list and search scoring are ported from
//! Dualyrics (https://github.com/morpheusadam/Dualyrics, MIT License,
//! Copyright (c) 2026 morpheusadam and Dualyrics contributors).
use std::sync::OnceLock;
use std::time::Duration;

use anyhow::{anyhow, Result};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::net::Net;

const API: &str = "https://lrclib.net/api";
const UA: &str = "Nava/0.1 (desktop music player)";
const FREE_URL: &str = "https://translate.googleapis.com/translate_a/single";
const FREE_CHARS: usize = 1800;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LyricLine {
    pub t: f64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Lyrics {
    pub synced: Option<String>,
    pub plain: Option<String>,
    /// Parsed synced lines (empty when only plain lyrics exist).
    pub lines: Vec<LyricLine>,
    /// "lrclib" | "youtube" | "" (not found)
    pub source: String,
}

// ---------------------------------------------------------------- LRC parsing (Dualyrics)

fn re(cell: &'static OnceLock<Regex>, pat: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pat).expect("valid regex"))
}

pub fn parse_lrc(text: &str) -> Vec<LyricLine> {
    static TS: OnceLock<Regex> = OnceLock::new();
    static ANY: OnceLock<Regex> = OnceLock::new();
    static WORD: OnceLock<Regex> = OnceLock::new();
    static OFF: OnceLock<Regex> = OnceLock::new();
    static SP: OnceLock<Regex> = OnceLock::new();
    let ts = re(&TS, r"\[(\d{1,3}):(\d{1,2})(?:[.:](\d{1,3}))?\]");
    let any = re(&ANY, r"\[[^\]]*\]");
    let word = re(&WORD, r"<\d{1,3}:\d{1,2}(?:[.:]\d{1,3})?>");
    let off = re(&OFF, r"(?i)\[offset:\s*([+-]?\d+)\s*\]");
    let sp = re(&SP, r"\s{2,}");
    let offset = off.captures(text).and_then(|c| c[1].parse::<i64>().ok()).map(|ms| ms as f64 / 1000.0).unwrap_or(0.0);
    let mut out: Vec<(f64, usize, String)> = vec![];
    for (n, row) in text.lines().enumerate() {
        let stamps: Vec<_> = ts.captures_iter(row).collect();
        if stamps.is_empty() {
            continue;
        }
        let words = word.replace_all(&any.replace_all(row, ""), "").trim().to_string();
        let words = sp.replace_all(&words, " ").to_string();
        for c in stamps {
            let mm: f64 = c[1].parse().unwrap_or(0.0);
            let ss: f64 = c[2].parse().unwrap_or(0.0);
            let frac = c.get(3).map(|m| m.as_str().parse::<f64>().unwrap_or(0.0) / 10f64.powi(m.as_str().len() as i32)).unwrap_or(0.0);
            out.push(((mm * 60.0 + ss + frac - offset).max(0.0), n, words.clone()));
        }
    }
    out.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal).then(a.1.cmp(&b.1)));
    out.into_iter().map(|(t, _, text)| LyricLine { t: (t * 1000.0).round() / 1000.0, text }).collect()
}

// ---------------------------------------------------------------- title / artist cleaning (Dualyrics)

const JUNK: &str = r"official|video|audio|lyrics?|visuali[sz]er|remaster(?:ed)?|live|version|edit|mix|feat\.?|ft\.?|featuring|with|prod\.?|explicit|clean|hd|hq|4k|8k|m/?v|color coded|from|ost|soundtrack|mono|stereo|deluxe|bonus|demo|acoustic|karaoke|sped up|slowed|reverb|extended|radio|single|anniversary|music";

pub fn clean_title(title: &str) -> String {
    static BR: OnceLock<Regex> = OnceLock::new();
    static DASH: OnceLock<Regex> = OnceLock::new();
    static FEAT: OnceLock<Regex> = OnceLock::new();
    static PIPE: OnceLock<Regex> = OnceLock::new();
    static TAIL: OnceLock<Regex> = OnceLock::new();
    static SP: OnceLock<Regex> = OnceLock::new();
    let br = BR.get_or_init(|| Regex::new(&format!(r"(?i)\s*[\(\[【「（][^\)\]】」）]*?\b(?:{JUNK})\b[^\)\]】」）]*[\)\]】」）]")).expect("re"));
    let dash = re(&DASH, r"(?i)\s+[-–—]\s+[^-–—]*\b(?:remaster(?:ed)?|live|version|edit|mix|mono|stereo|demo|acoustic|single|radio|from|recorded|session|bonus|anniversary)\b.*$");
    let feat = re(&FEAT, r"(?i)\s+(?:feat\.?|ft\.?|featuring)\s+.*$");
    let pipe = re(&PIPE, r"\s*[|｜•].*$");
    let tail = re(&TAIL, r"(?i)\s*\b(?:official\s+)?(?:music\s+|lyric\s+)?(?:video|audio|visualizer)\s*$");
    let sp = re(&SP, r"\s{2,}");
    let mut t = title.to_string();
    for _ in 0..3 {
        let t2 = br.replace_all(&t, "").to_string();
        if t2 == t {
            break;
        }
        t = t2;
    }
    t = pipe.replace(&t, "").to_string();
    t = dash.replace(&t, "").to_string();
    t = feat.replace(&t, "").to_string();
    t = tail.replace(&t, "").to_string();
    let t = sp.replace_all(&t, " ").trim_matches(|c: char| c.is_whitespace() || "-–—\"'“”".contains(c)).to_string();
    if t.is_empty() { title.trim().to_string() } else { t }
}

pub fn clean_artist(artist: &str) -> String {
    static TOPIC: OnceLock<Regex> = OnceLock::new();
    static VEVO: OnceLock<Regex> = OnceLock::new();
    static OFFICIAL: OnceLock<Regex> = OnceLock::new();
    static SPLIT: OnceLock<Regex> = OnceLock::new();
    let a = re(&TOPIC, r"(?i)\s*-\s*Topic$").replace(artist.trim(), "").to_string();
    let a = re(&VEVO, r"([a-z0-9])VEVO$").replace(&a, "$1").to_string();
    let a = re(&OFFICIAL, r"(?i)\s*\b(?:VEVO|Official(?: Channel)?)$").replace(&a, "").to_string();
    let a = re(&SPLIT, r"(?i)\s*(?:,|;|/|\bfeat\.?|\bft\.?|\bfeaturing\b| x | & )\s*").split(&a).next().unwrap_or("").to_string();
    a.trim().to_string()
}

fn split_artist_title(title: &str) -> Option<(String, String)> {
    static D: OnceLock<Regex> = OnceLock::new();
    let mut parts = re(&D, r"\s+[-–—~]\s+").splitn(title, 2);
    let (a, t) = (parts.next()?.trim(), parts.next()?.trim());
    if a.is_empty() || t.is_empty() {
        return None;
    }
    Some((clean_artist(a), clean_title(t)))
}

/// Ordered, de-duplicated (track, artist) pairs to try after the exact lookup failed.
pub fn candidates(title: &str, artist: &str) -> Vec<(String, String)> {
    static CH: OnceLock<Regex> = OnceLock::new();
    let mut out: Vec<(String, String)> = vec![];
    let mut add = |t: &str, a: &str| {
        let (t, a) = (t.trim(), a.trim());
        if !t.is_empty() && !out.iter().any(|(x, y)| x.to_lowercase() == t.to_lowercase() && y.to_lowercase() == a.to_lowercase()) {
            out.push((t.to_string(), a.to_string()));
        }
    };
    let (ct, ca) = (clean_title(title), clean_artist(artist));
    let split = split_artist_title(title);
    let channel_like = re(&CH, r"(?i)vevo|topic|official|records|music|tv|channel|nation|vibes").is_match(artist);
    if let (Some((a, t)), true) = (&split, channel_like) {
        add(t, a);
    }
    add(&ct, &ca);
    if ca != artist.trim() {
        add(&ct, artist.trim());
    }
    if let Some((a, t)) = &split {
        add(t, a);
    }
    out
}

fn norm_words(s: &str, sort: bool) -> String {
    let s: String = s.to_lowercase().chars().map(|c| if c.is_alphanumeric() || c.is_whitespace() { c } else { ' ' }).collect();
    let mut w: Vec<&str> = s.split_whitespace().collect();
    if sort {
        w.sort_unstable();
    }
    w.join(" ")
}

fn sim(a: &str, b: &str) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    strsim::normalized_levenshtein(a, b)
}

/// Search-hit quality: synced lyrics, matching length, similar title and artist (Dualyrics scoring).
fn score(j: &Value, duration: f64, wanted: &[(String, String)]) -> f64 {
    let s = |k: &str| j.get(k).and_then(Value::as_str).unwrap_or("");
    let title = norm_words(&clean_title(if s("trackName").is_empty() { s("name") } else { s("trackName") }), false);
    let artist = norm_words(s("artistName"), true);
    let mut sc = 0.0;
    sc += 3.0 * wanted.iter().map(|(t, _)| sim(&norm_words(&clean_title(t), false), &title)).fold(0.0, f64::max);
    sc += 3.0 * wanted.iter().filter(|(_, a)| !a.is_empty()).map(|(_, a)| sim(&norm_words(a, true), &artist)).fold(0.0, f64::max);
    if !s("syncedLyrics").is_empty() {
        sc += 4.0;
    } else if !s("plainLyrics").is_empty() {
        sc += 1.0;
    }
    if j.get("instrumental").and_then(Value::as_bool).unwrap_or(false) {
        sc -= 3.0;
    }
    if let (true, Some(d)) = (duration > 0.0, j.get("duration").and_then(Value::as_f64)) {
        let diff = (d - duration).abs();
        sc += if diff <= 2.0 { 3.0 } else if diff <= 6.0 { 1.0 } else if diff > 20.0 { -4.0 } else { 0.0 };
    }
    sc
}

fn from_value(v: &Value) -> Lyrics {
    let s = |k: &str| v.get(k).and_then(Value::as_str).filter(|s| !s.trim().is_empty()).map(String::from);
    let synced = s("syncedLyrics");
    let lines = synced.as_deref().map(parse_lrc).unwrap_or_default();
    Lyrics { synced, plain: s("plainLyrics"), lines, source: "lrclib".into() }
}

async fn lrclib_get(net: &Net, path: &str, params: &[(&str, String)]) -> Result<Option<Value>> {
    let mut url = url::Url::parse(&format!("{API}/{path}"))?;
    {
        let mut q = url.query_pairs_mut();
        for (k, v) in params.iter().filter(|(_, v)| !v.is_empty()) {
            q.append_pair(k, v);
        }
    }
    let r = net.send(|c| c.get(url.as_str()).header("User-Agent", UA).timeout(Duration::from_secs(15))).await?;
    if r.status().as_u16() == 404 {
        return Ok(None);
    }
    if !r.status().is_success() {
        return Err(anyhow!("LRCLIB HTTP {}", r.status()));
    }
    Ok(Some(r.json().await?))
}

/// get(exact) -> get(cleaned candidates) -> search(candidates, free text). Prefers synced lyrics.
pub async fn lrclib(net: &Net, title: &str, artist: &str, album: &str, duration: Option<u32>) -> Result<Option<Lyrics>> {
    let dur = duration.map(|d| d.to_string()).unwrap_or_default();
    let durf = duration.map(f64::from).unwrap_or(0.0);
    let cands = candidates(title, artist);
    let mut plain: Option<Lyrics> = None;
    let mut gets: Vec<(String, String, String)> = vec![(title.into(), artist.into(), album.into())];
    gets.extend(cands.iter().map(|(t, a)| (t.clone(), a.clone(), String::new())));
    for (i, (t, a, al)) in gets.iter().enumerate() {
        let p = [("track_name", t.clone()), ("artist_name", a.clone()), ("album_name", al.clone()), ("duration", dur.clone())];
        match lrclib_get(net, "get", &p).await {
            Ok(Some(v)) => {
                let l = from_value(&v);
                if !l.lines.is_empty() {
                    return Ok(Some(l));
                }
                if l.plain.is_some() && plain.is_none() {
                    plain = Some(l);
                }
            }
            Ok(None) => {}
            Err(e) if i == 0 => return Err(e),
            Err(e) => tracing::info!("lrclib get failed: {e}"),
        }
    }
    let mut searches: Vec<Vec<(&str, String)>> = cands.iter().take(2).map(|(t, a)| vec![("track_name", t.clone()), ("artist_name", a.clone())]).collect();
    searches.push(vec![("q", format!("{} {}", clean_artist(artist), clean_title(title)))]);
    let wanted = if cands.is_empty() { vec![(title.to_string(), artist.to_string())] } else { cands.clone() };
    for p in searches {
        let arr = match lrclib_get(net, "search", &p).await {
            Ok(Some(Value::Array(a))) if !a.is_empty() => a,
            Ok(_) => continue,
            Err(e) => {
                tracing::info!("lrclib search failed: {e}");
                continue;
            }
        };
        let best = arr.iter().take(20).max_by(|a, b| score(a, durf, &wanted).partial_cmp(&score(b, durf, &wanted)).unwrap_or(std::cmp::Ordering::Equal));
        let Some(best) = best else { continue };
        if durf > 0.0 && best.get("duration").and_then(Value::as_f64).is_some_and(|d| (d - durf).abs() > 25.0) {
            continue; // probably a different song
        }
        let l = from_value(best);
        if !l.lines.is_empty() {
            return Ok(Some(l));
        }
        if l.plain.is_some() && plain.is_none() {
            plain = Some(l);
        }
    }
    Ok(plain)
}

// ---------------------------------------------------------------- Persian translation (Dualyrics FreeGoogle)

async fn translate_one(net: &Net, text: &str, target: &str) -> Result<(String, String)> {
    let mut url = url::Url::parse(FREE_URL)?;
    url.query_pairs_mut().append_pair("client", "gtx").append_pair("sl", "auto").append_pair("tl", target).append_pair("dt", "t").append_pair("q", text);
    // Google rate-limits busy exits (HTTP 429): try the active lane first, then the other lanes.
    let mut r = net.send(|c| c.get(url.as_str()).timeout(Duration::from_secs(15))).await?;
    if r.status().as_u16() == 429 {
        for p in net.meta_order() {
            match net.client_for(&p).get(url.as_str()).timeout(Duration::from_secs(15)).send().await {
                Ok(x) if x.status().is_success() => {
                    r = x;
                    break;
                }
                _ => continue,
            }
        }
    }
    if !r.status().is_success() {
        return Err(anyhow!("translate HTTP {}", r.status()));
    }
    let j: Value = r.json().await?;
    let out: String = j.get(0).and_then(Value::as_array).map(|a| a.iter().filter_map(|seg| seg.get(0).and_then(Value::as_str)).collect()).unwrap_or_default();
    let detected = j.get(2).and_then(Value::as_str).unwrap_or("").to_string();
    Ok((out, detected))
}

/// Translates lines (one output per input, same order). Empty lines stay empty; songs already in
/// the target language return an empty list (nothing to show).
pub async fn translate(net: &Net, lines: &[String], target: &str) -> Result<Vec<String>> {
    let mut uniq: Vec<String> = vec![];
    for l in lines.iter().filter(|l| !l.trim().is_empty()) {
        if !uniq.contains(l) {
            uniq.push(l.clone());
        }
    }
    if uniq.is_empty() {
        return Ok(vec![]);
    }
    let mut chunks: Vec<Vec<String>> = vec![vec![]];
    let mut size = 0;
    for l in &uniq {
        if chunks.last().is_some_and(|c| !c.is_empty()) && size + l.len() + 1 > FREE_CHARS {
            chunks.push(vec![]);
            size = 0;
        }
        if let Some(c) = chunks.last_mut() {
            c.push(l.clone());
        }
        size += l.len() + 1;
    }
    let mut done: Vec<String> = vec![];
    for ch in chunks.into_iter().filter(|c| !c.is_empty()) {
        let (text, det) = translate_one(net, &ch.join("\n"), target).await?;
        if det == target {
            return Ok(vec![]);
        }
        let parts: Vec<String> = text.split('\n').map(|s| s.trim().to_string()).collect();
        if parts.len() == ch.len() {
            done.extend(parts);
        } else {
            for l in &ch {
                done.push(translate_one(net, l, target).await.map(|r| r.0.trim().to_string()).unwrap_or_default());
            }
        }
    }
    Ok(lines
        .iter()
        .map(|l| if l.trim().is_empty() { String::new() } else { uniq.iter().position(|u| u == l).and_then(|p| done.get(p).cloned()).unwrap_or_default() })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_lrc() {
        let l = parse_lrc("[ar:x]\n[00:01.50]Hello\n[00:03.00][00:05.25]Again <00:03.10>word\n");
        assert_eq!(l.len(), 3);
        assert_eq!(l[0], LyricLine { t: 1.5, text: "Hello".into() });
        assert_eq!(l[1].text, "Again word");
        assert!((l[2].t - 5.25).abs() < 1e-9);
    }

    #[test]
    fn cleans_titles() {
        assert_eq!(clean_title("Shape of You (Official Video)"), "Shape of You");
        assert_eq!(clean_title("Song feat. Someone"), "Song");
        assert_eq!(clean_title("Hello [Remastered 2011]"), "Hello");
        assert_eq!(clean_artist("Adele - Topic"), "Adele");
        assert_eq!(clean_artist("Ed Sheeran, Justin Bieber"), "Ed Sheeran");
        let c = candidates("Ed Sheeran - Perfect (Official Music Video)", "Ed Sheeran VEVO");
        assert!(c.iter().any(|(t, a)| t == "Perfect" && a == "Ed Sheeran"));
    }
}
