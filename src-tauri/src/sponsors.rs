//! Remote sponsor-slot config: fetched from one public JSON file, cached on disk, fails silently.
//! Nothing is shown unless the file says `enabled: true`. No user data is ever sent (plain GET).
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::net::Net;
use crate::paths;

/// The ONE place the remote config URL lives.
pub const CONFIG_URL: &str = "https://raw.githubusercontent.com/morpheusadam/nava-music/main/sponsors.json";
/// Refresh period of the background task.
pub const REFRESH_EVERY: Duration = Duration::from_secs(12 * 3600);
const TIMEOUT: Duration = Duration::from_secs(5);
const MAX_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Slot {
    pub id: String,
    /// sidebar | feed | empty | pet
    pub placement: String,
    pub title: String,
    pub subtitle: String,
    pub image: String,
    pub url: String,
    pub accent: String,
    /// ISO date (YYYY-MM-DD) or empty.
    pub start: String,
    pub end: String,
    pub weight: f64,
    /// ISO country codes; empty = everywhere.
    pub countries: Vec<String>,
    /// 0 = unlimited.
    pub max_per_day: u32,
}

/// A donation button (https `url`) or a crypto entry (`address`, shown with copy + local QR).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Donate {
    pub label: String,
    pub url: String,
    pub icon: String,
    pub address: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SponsorConfig {
    pub version: u32,
    pub enabled: bool,
    pub support_url: String,
    pub slots: Vec<Slot>,
    /// Shown in Settings > About "Support Nava" whether or not sponsor slots are enabled.
    pub donate: Vec<Donate>,
}

fn cache_path() -> std::path::PathBuf {
    paths::local_root().join("sponsors.json")
}

/// Last good config from disk (default = disabled, no slots).
pub fn cached() -> SponsorConfig {
    std::fs::read_to_string(cache_path()).ok().and_then(|s| parse(&s)).unwrap_or_default()
}

/// Parses and sanitizes a config (https-only links and images).
pub fn parse(text: &str) -> Option<SponsorConfig> {
    let mut c: SponsorConfig = serde_json::from_str(text).ok()?;
    if !c.support_url.starts_with("https://") {
        c.support_url.clear();
    }
    c.slots.retain(|s| !s.id.is_empty() && s.url.starts_with("https://"));
    for d in &mut c.donate {
        if !d.url.starts_with("https://") {
            d.url.clear();
        }
        // Wallet addresses: plain alphanumerics (plus : for URIs like "bitcoin:"), bounded length.
        if d.address.len() > 128 || !d.address.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == ':') {
            d.address.clear();
        }
        d.label.truncate(40);
        d.icon.truncate(24);
    }
    c.donate.retain(|d| !d.label.is_empty() && (!d.url.is_empty() || !d.address.is_empty()));
    for s in &mut c.slots {
        if !s.image.starts_with("https://") {
            s.image.clear();
        }
        if s.weight <= 0.0 {
            s.weight = 1.0;
        }
    }
    Some(c)
}

/// One GET (no cookies, no identifiers); writes the cache only when the body parses.
pub async fn refresh(net: &Net) -> Option<SponsorConfig> {
    let resp = net.client().get(CONFIG_URL).timeout(TIMEOUT).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let bytes = resp.bytes().await.ok()?;
    if bytes.len() > MAX_BYTES {
        return None;
    }
    let text = String::from_utf8(bytes.to_vec()).ok()?;
    let cfg = parse(&text)?;
    let _ = std::fs::write(cache_path(), serde_json::to_string(&cfg).ok()?);
    Some(cfg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn donate_entries_are_sanitized() {
        let c = cached_from(r#"{"donate":[{"label":"Ko-fi","url":"https://ko-fi.com/x"},{"label":"Bad","url":"http://x"},{"label":"USDT (TRC20)","address":"TXyz123abc"},{"label":"Evil","address":"<script>"}]}"#);
        let l: Vec<_> = c.donate.iter().map(|d| d.label.as_str()).collect();
        assert_eq!(l, ["Ko-fi", "USDT (TRC20)"]);
    }

    #[test]
    fn empty_and_bad_config_is_disabled() {
        assert!(!cached_from("{}").enabled);
        assert!(parse("not json").is_none());
    }

    fn cached_from(s: &str) -> SponsorConfig {
        parse(s).unwrap()
    }

    #[test]
    fn sanitizes_links() {
        let c = cached_from(r#"{"enabled":true,"support_url":"http://x","slots":[{"id":"a","url":"https://a.example","image":"http://i"},{"id":"b","url":"javascript:1"}]}"#);
        assert!(c.support_url.is_empty());
        assert_eq!(c.slots.len(), 1);
        assert!(c.slots[0].image.is_empty());
        assert_eq!(c.slots[0].weight, 1.0);
    }
}
