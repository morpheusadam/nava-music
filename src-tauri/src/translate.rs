//! Lyric translation chain: Gemini (the user's own free API keys) -> keyless Google Translate (with rest /
//! backoff after failures) -> a clear "unavailable" error. Results are cached per track by the caller.
//!
//! Ported from Dualyrics translate.py / keypool.py (https://github.com/morpheusadam/Dualyrics, MIT License,
//! Copyright (c) 2026 morpheusadam and Dualyrics contributors): whole-song prompt, repeated lines sent once,
//! line-count check, per model x key cooldown after HTTP 429, FreeGoogle rest 15 s doubling to 2 min.
//!
//! Keys live only in Windows Credential Manager (service "Nava", entry "gemini_api_keys"), never in
//! settings.json or logs. "Use Dualyrics keys" decrypts Dualyrics' own DPAPI blob at runtime (read only,
//! nothing is copied).
use std::collections::HashMap;
use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};
use base64::Engine;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::net::Net;

pub const GEMINI_URL: &str = "https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent";
const FREE_URL: &str = "https://translate.googleapis.com/translate_a/single";
const FREE_CHARS: usize = 1800;
pub const MODELS: [&str; 4] = ["gemini-flash-latest", "gemini-2.5-flash", "gemini-flash-lite-latest", "gemini-2.5-flash-lite"];
const KR_KEYS: &str = "gemini_api_keys";
const FREE_REST: (f64, f64) = (15.0, 120.0);

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Translated {
    pub lines: Vec<String>,
    /// "gemini" | "free" | "same" (already in the target language)
    pub provider: String,
}

// ---------------------------------------------------------------- keys

/// The user's own keys from Credential Manager (one per line).
pub fn own_keys() -> Vec<String> {
    crate::auth::kr_get(KR_KEYS).map(|s| split_keys(&s)).unwrap_or_default()
}

fn split_keys(s: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for k in s.split(|c: char| c == '\n' || c == ',' || c == ';' || c.is_whitespace()).map(str::trim).filter(|k| k.len() >= 20) {
        if !out.iter().any(|x| x == k) {
            out.push(k.to_string());
        }
    }
    out
}

pub fn set_own_keys(text: &str) -> Result<usize> {
    let keys = split_keys(text);
    if keys.is_empty() {
        crate::auth::kr_del(KR_KEYS);
        return Ok(0);
    }
    crate::auth::kr_set(KR_KEYS, &keys.join("\n"))?;
    Ok(keys.len())
}

pub fn clear_own_keys() {
    crate::auth::kr_del(KR_KEYS);
}

/// Dualyrics keeps its keys DPAPI-encrypted for this Windows user in %APPDATA%\Dualyrics\settings.json
/// ("gemini_keys_protected": "dpapi:<base64>"). Decrypted in memory only.
pub fn dualyrics_keys() -> Vec<String> {
    let Some(path) = dirs::config_dir().map(|d| d.join("Dualyrics").join("settings.json")) else { return vec![] };
    let Ok(text) = std::fs::read_to_string(path) else { return vec![] };
    let Ok(v) = serde_json::from_str::<Value>(&text) else { return vec![] };
    let Some(blob) = v.get("gemini_keys_protected").and_then(Value::as_str) else { return vec![] };
    let Some((kind, data)) = blob.split_once(':') else { return vec![] };
    let Ok(raw) = base64::engine::general_purpose::STANDARD.decode(data) else { return vec![] };
    let raw = match kind {
        "dpapi" => match crate::auth::dpapi_unprotect(&raw) {
            Ok(r) => r,
            Err(_) => return vec![],
        },
        "b64" => raw,
        _ => return vec![],
    };
    let off: Vec<String> = v.get("gemini_keys_off").and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_lowercase)).collect()).unwrap_or_default();
    serde_json::from_slice::<Vec<String>>(&raw)
        .unwrap_or_default()
        .into_iter()
        .filter(|k| !off.contains(&fingerprint(k)))
        .collect()
}

/// Same fingerprint as Dualyrics keypool (sha256, first 12 hex chars).
fn fingerprint(key: &str) -> String {
    use sha2::Digest;
    hex::encode(sha2::Sha256::digest(key.as_bytes()))[..12].to_string()
}

pub fn mask(key: &str) -> String {
    if key.len() <= 8 { "****".into() } else { format!("{}...{}", &key[..4], &key[key.len() - 4..]) }
}

pub fn keys(use_dualyrics: bool) -> Vec<String> {
    let mut k = own_keys();
    if use_dualyrics {
        for d in dualyrics_keys() {
            if !k.contains(&d) {
                k.push(d);
            }
        }
    }
    k
}

// ---------------------------------------------------------------- rest / cooldown state

struct State {
    /// (model, key fingerprint) -> skip until
    cool: HashMap<(String, String), Instant>,
    free_until: Option<Instant>,
    free_rest: f64,
}

static ST: Mutex<Option<State>> = parking_lot::const_mutex(None);

fn with<T>(f: impl FnOnce(&mut State) -> T) -> T {
    let mut g = ST.lock();
    let s = g.get_or_insert_with(|| State { cool: HashMap::new(), free_until: None, free_rest: FREE_REST.0 });
    f(s)
}

pub fn cooling(model: &str, key: &str) -> bool {
    with(|s| s.cool.get(&(model.to_string(), fingerprint(key))).is_some_and(|t| *t > Instant::now()))
}

pub fn cooldown(model: &str, key: &str, secs: f64) {
    with(|s| {
        s.cool.insert((model.to_string(), fingerprint(key)), Instant::now() + Duration::from_secs_f64(secs));
    });
}

pub fn free_resting() -> bool {
    with(|s| s.free_until.is_some_and(|t| t > Instant::now()))
}

fn free_failed() {
    with(|s| {
        s.free_until = Some(Instant::now() + Duration::from_secs_f64(s.free_rest));
        s.free_rest = (s.free_rest * 2.0).min(FREE_REST.1);
    });
}

fn free_ok() {
    with(|s| {
        s.free_until = None;
        s.free_rest = FREE_REST.0;
    });
}

/// Seconds a model x key is skipped after HTTP 429: daily quota -> 6 h, else the server's retryDelay, else 90 s.
pub fn rate_limit_wait(msg: &str, raw: &str) -> f64 {
    let all = format!("{msg} {raw}").to_lowercase();
    if all.contains("perday") || all.contains("per day") || all.contains("daily") {
        return 6.0 * 3600.0;
    }
    let re = regex::Regex::new(r#""retryDelay"\s*:\s*"(\d+(?:\.\d+)?)s""#).expect("re");
    re.captures(raw).and_then(|c| c[1].parse::<f64>().ok()).map(|s| s.max(5.0)).unwrap_or(90.0)
}

// ---------------------------------------------------------------- Gemini

fn prompt(lines: &[String], title: &str, artist: &str, target: &str, note: &str) -> String {
    let lang = if target == "fa" { "Persian (فارسی)".to_string() } else { target.to_string() };
    let numbered: String = lines.iter().enumerate().map(|(i, l)| format!("{}. {}\n", i + 1, l)).collect();
    format!(
        "You translate song lyrics into {lang}.\nStyle: natural, poetic but faithful, easy to sing along; everyday modern {lang}.\n\
         Song: \"{title}\" by {artist}. Read all lines first so the translation follows the whole song.\n\
         Rules: exactly one translated line per input line, same order, no numbering, no notes. \
         Repeated lines get the same translation. Keep names as they are.\n{note}\
         Return JSON: {{\"source_language\": \"<ISO 639-1 code of the lyrics>\", \"lines\": [...]}} where \"lines\" has exactly {} strings.\nLines:\n{numbered}",
        lines.len()
    )
}

enum Ask {
    Ok(Value),
    /// try the next pair
    Skip(String),
}

async fn gemini_once(net: &Net, model: &str, key: &str, prompt: &str) -> Ask {
    let mut gen = json!({ "temperature": 0.4, "responseMimeType": "application/json" });
    let m = model.to_lowercase();
    if (m.contains("2.5-flash") || m.ends_with("-latest")) && !m.contains("pro") {
        gen["thinkingConfig"] = json!({ "thinkingBudget": 0 });
    }
    let safety: Vec<Value> = ["HARM_CATEGORY_HARASSMENT", "HARM_CATEGORY_HATE_SPEECH", "HARM_CATEGORY_SEXUALLY_EXPLICIT", "HARM_CATEGORY_DANGEROUS_CONTENT"]
        .iter()
        .map(|c| json!({ "category": c, "threshold": "BLOCK_NONE" }))
        .collect();
    let body = json!({ "contents": [{ "role": "user", "parts": [{ "text": prompt }] }], "generationConfig": gen, "safetySettings": safety });
    let url = GEMINI_URL.replace("{model}", model);
    let r = match net.send(|c| c.post(&url).header("x-goog-api-key", key).json(&body).timeout(Duration::from_secs(40))).await {
        Ok(r) => r,
        Err(e) => return Ask::Skip(format!("{model}: network: {e}")),
    };
    let status = r.status().as_u16();
    if !r.status().is_success() {
        let raw: String = r.text().await.unwrap_or_default().chars().take(4000).collect();
        let msg = serde_json::from_str::<Value>(&raw).ok().and_then(|v| v.pointer("/error/message").and_then(Value::as_str).map(String::from)).unwrap_or_default();
        let msg: String = msg.chars().take(160).collect();
        match status {
            429 => cooldown(model, key, rate_limit_wait(&msg, &raw)),
            400 | 401 | 403 => cooldown(model, key, 3600.0), // bad / disabled key
            404 => cooldown(model, key, 24.0 * 3600.0),      // model not offered
            _ => cooldown(model, key, 30.0),
        }
        return Ask::Skip(format!("{model} key {}: HTTP {status} {msg}", mask(key)));
    }
    let j: Value = match r.json().await {
        Ok(j) => j,
        Err(e) => return Ask::Skip(format!("{model}: bad JSON: {e}")),
    };
    let text: String = j
        .pointer("/candidates/0/content/parts")
        .and_then(Value::as_array)
        .map(|p| p.iter().filter(|x| !x.get("thought").and_then(Value::as_bool).unwrap_or(false)).filter_map(|x| x.get("text").and_then(Value::as_str)).collect())
        .unwrap_or_default();
    let text = text.trim().trim_start_matches("```json").trim_start_matches("```").trim_end_matches("```").trim().to_string();
    match serde_json::from_str::<Value>(&text) {
        Ok(v) => Ask::Ok(v),
        Err(_) => Ask::Skip(format!("{model}: answer was not JSON (blocked or cut)")),
    }
}

/// Lines from a Gemini answer, only when the count matches.
fn fit(n: usize, v: &Value) -> Option<(Vec<String>, String)> {
    let items = v.get("lines").and_then(Value::as_array).or_else(|| v.as_array()).or_else(|| v.as_object().and_then(|o| o.values().find_map(Value::as_array)))?;
    let src = v.get("source_language").and_then(Value::as_str).unwrap_or("").to_string();
    let out: Vec<String> = items.iter().map(|x| x.as_str().map(str::to_string).unwrap_or_else(|| x.to_string())).map(|s| strip_number(s.trim()).to_string()).collect();
    (out.len() == n).then_some((out, src))
}

fn strip_number(s: &str) -> &str {
    let t = s.trim_start_matches(|c: char| c.is_ascii_digit());
    if t.len() < s.len() {
        if let Some(r) = t.strip_prefix(". ").or_else(|| t.strip_prefix(") ")) {
            return r;
        }
    }
    s
}

pub async fn gemini(net: &Net, keys: &[String], uniq: &[String], title: &str, artist: &str, target: &str) -> Result<(Vec<String>, String)> {
    let mut errors: Vec<String> = vec![];
    let mut note = String::new();
    let mut tried = 0;
    for model in MODELS {
        for key in keys {
            if cooling(model, key) {
                continue;
            }
            tried += 1;
            match gemini_once(net, model, key, &prompt(uniq, title, artist, target, &note)).await {
                Ask::Ok(v) => {
                    if let Some(r) = fit(uniq.len(), &v) {
                        return Ok(r);
                    }
                    let got = v.get("lines").and_then(Value::as_array).map(|a| a.len()).unwrap_or(0);
                    note = format!("IMPORTANT: your previous answer had {got} lines; it must have exactly {}.\n", uniq.len());
                    errors.push(format!("{model}: wrong line count ({got} of {})", uniq.len()));
                    if errors.len() >= 3 {
                        return Err(anyhow!(errors.join("; ")));
                    }
                }
                Ask::Skip(e) => {
                    tracing::info!("gemini translate: {e}");
                    errors.push(e);
                }
            }
            if tried >= 6 {
                return Err(anyhow!(errors.join("; ")));
            }
        }
    }
    if tried == 0 {
        return Err(anyhow!("all Gemini keys are resting (rate limit or daily quota)"));
    }
    Err(anyhow!(errors.join("; ")))
}

// ---------------------------------------------------------------- free Google

async fn free_one(net: &Net, text: &str, target: &str) -> Result<(String, String)> {
    let mut url = url::Url::parse(FREE_URL)?;
    url.query_pairs_mut().append_pair("client", "gtx").append_pair("sl", "auto").append_pair("tl", target).append_pair("dt", "t").append_pair("q", text);
    let get = |c: reqwest::Client| c.get(url.as_str()).timeout(Duration::from_secs(12));
    let mut last = String::new();
    // Busy exits answer 429: the active lane, then each other lane, then one short backoff and a second round.
    for round in 0..2 {
        if round == 1 {
            tokio::time::sleep(Duration::from_millis(1800)).await;
        }
        let mut clients = vec![net.client()];
        clients.extend(net.meta_order().iter().map(|p| net.client_for(p)));
        for c in clients {
            match get(c).send().await {
                Ok(r) if r.status().is_success() => {
                    let j: Value = r.json().await?;
                    let out: String = j.get(0).and_then(Value::as_array).map(|a| a.iter().filter_map(|seg| seg.get(0).and_then(Value::as_str)).collect()).unwrap_or_default();
                    let detected = j.get(2).and_then(Value::as_str).unwrap_or("").to_string();
                    return Ok((out, detected));
                }
                Ok(r) => last = format!("HTTP {}", r.status().as_u16()),
                Err(e) => last = format!("network: {e}"),
            }
        }
    }
    Err(anyhow!("Google Translate {last}"))
}

pub async fn free(net: &Net, uniq: &[String], target: &str) -> Result<(Vec<String>, String)> {
    if free_resting() {
        return Err(anyhow!("Google Translate is resting after a rate limit"));
    }
    let r = free_inner(net, uniq, target).await;
    match &r {
        Ok(_) => free_ok(),
        Err(_) => free_failed(),
    }
    r
}

async fn free_inner(net: &Net, uniq: &[String], target: &str) -> Result<(Vec<String>, String)> {
    let mut chunks: Vec<Vec<String>> = vec![vec![]];
    let mut size = 0;
    for l in uniq {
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
    let mut detected = String::new();
    for ch in chunks.into_iter().filter(|c| !c.is_empty()) {
        let (text, det) = free_one(net, &ch.join("\n"), target).await?;
        if detected.is_empty() {
            detected = det;
        }
        let parts: Vec<String> = text.split('\n').map(|s| s.trim().to_string()).collect();
        if parts.len() == ch.len() {
            done.extend(parts);
        } else {
            for l in &ch {
                done.push(free_one(net, l, target).await.map(|r| r.0.trim().to_string()).unwrap_or_default());
            }
        }
    }
    Ok((done, detected))
}

// ---------------------------------------------------------------- facade

/// Translate lyric lines (one output per input, same order; empty lines stay empty).
pub async fn translate(net: &Net, lines: &[String], target: &str, title: &str, artist: &str, use_dualyrics: bool) -> Result<Translated> {
    let mut uniq: Vec<String> = vec![];
    for l in lines.iter().map(|l| l.trim()).filter(|l| !l.is_empty()) {
        if !uniq.iter().any(|u| u == l) {
            uniq.push(l.to_string());
        }
    }
    if uniq.is_empty() {
        return Ok(Translated { lines: vec![], provider: "same".into() });
    }
    if target == "fa" && looks_persian(&uniq) {
        return Ok(Translated { lines: vec![], provider: "same".into() });
    }
    let mut notes: Vec<String> = vec![];
    let ks = keys(use_dualyrics);
    let mut got: Option<(Vec<String>, String, &str)> = None;
    if !ks.is_empty() {
        match gemini(net, &ks, &uniq, title, artist, target).await {
            Ok((out, src)) => got = Some((out, src, "gemini")),
            Err(e) => {
                tracing::warn!("gemini translation failed, trying Google Translate: {e}");
                notes.push(format!("Gemini: {e}"));
            }
        }
    } else {
        notes.push("no Gemini key".into());
    }
    if got.is_none() {
        match free(net, &uniq, target).await {
            Ok((out, src)) => got = Some((out, src, "free")),
            Err(e) => notes.push(format!("Google Translate: {e}")),
        }
    }
    let Some((out, src, provider)) = got else {
        return Err(anyhow!("Translation unavailable ({})", notes.join("; ")));
    };
    if !src.is_empty() && src.split('-').next() == Some(target) {
        return Ok(Translated { lines: vec![], provider: "same".into() });
    }
    let full = lines
        .iter()
        .map(|l| {
            let l = l.trim();
            if l.is_empty() { String::new() } else { uniq.iter().position(|u| u == l).and_then(|p| out.get(p).cloned()).unwrap_or_default() }
        })
        .collect();
    Ok(Translated { lines: full, provider: provider.into() })
}

fn looks_persian(lines: &[String]) -> bool {
    let (mut ar, mut all) = (0usize, 0usize);
    for c in lines.iter().flat_map(|l| l.chars()).filter(|c| c.is_alphabetic()) {
        all += 1;
        if ('\u{0600}'..='\u{06FF}').contains(&c) || ('\u{FB50}'..='\u{FEFF}').contains(&c) {
            ar += 1;
        }
    }
    all > 0 && ar * 10 >= all * 7
}

/// Tiny request through each key with the first model; returns (masked key, ok, message).
pub async fn test_keys(net: &Net, keys: &[String]) -> Vec<(String, bool, String)> {
    let mut out = vec![];
    for k in keys {
        let mut res = (mask(k), false, String::new());
        for model in MODELS.iter().take(2) {
            match gemini_once(net, model, k, "Return JSON: {\"lines\": [\"ok\"]}").await {
                Ask::Ok(_) => {
                    res = (mask(k), true, format!("{model} OK"));
                    break;
                }
                Ask::Skip(e) => res.2 = e,
            }
        }
        out.push(res);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retry_delay_and_daily() {
        assert_eq!(rate_limit_wait("", r#"{"retryDelay": "31s"}"#), 31.0);
        assert_eq!(rate_limit_wait("Quota exceeded for GenerateRequestsPerDayPerProjectPerModel", ""), 6.0 * 3600.0);
        assert_eq!(rate_limit_wait("", ""), 90.0);
    }

    #[test]
    fn fits_lines() {
        let v = json!({ "source_language": "en", "lines": ["1. سلام", "خداحافظ"] });
        let (l, s) = fit(2, &v).expect("fit");
        assert_eq!(l, vec!["سلام".to_string(), "خداحافظ".to_string()]);
        assert_eq!(s, "en");
        assert!(fit(3, &v).is_none());
    }

    #[test]
    fn splits_and_masks_keys() {
        let k = split_keys("AIzaSyA1234567890123456789\n AIzaSyA1234567890123456789, short");
        assert_eq!(k.len(), 1);
        assert_eq!(mask(&k[0]), "AIza...6789");
        assert!(looks_persian(&["سلام دنیا".into()]));
        assert!(!looks_persian(&["hello world".into()]));
    }

    #[test]
    fn free_rest_doubles() {
        free_ok();
        assert!(!free_resting());
        free_failed();
        assert!(free_resting());
        free_ok();
    }

    /// Live check of the chain (real keys and lanes; prints only provider and lines, never keys).
    #[tokio::test]
    #[ignore]
    async fn live_chain() {
        let st = std::sync::Arc::new(parking_lot::RwLock::new(crate::settings::Settings::load()));
        let net = Net::new(st);
        println!("own keys: {}, dualyrics keys: {}", own_keys().len(), dualyrics_keys().len());
        let lines: Vec<String> = ["Is this the real life?", "Is this just fantasy?", "", "Is this the real life?"].iter().map(|s| s.to_string()).collect();
        let t = std::time::Instant::now();
        let r = translate(&net, &lines, "fa", "Bohemian Rhapsody", "Queen", true).await;
        match r {
            Ok(t2) => println!("provider {} in {} ms: {:?}", t2.provider, t.elapsed().as_millis(), t2.lines),
            Err(e) => println!("failed in {} ms: {e}", t.elapsed().as_millis()),
        }
        let t = std::time::Instant::now();
        match free(&net, &lines[..2], "fa").await {
            Ok((l, _)) => println!("free alone in {} ms: {:?}", t.elapsed().as_millis(), l),
            Err(e) => println!("free alone failed in {} ms: {e}", t.elapsed().as_millis()),
        }
    }
}
