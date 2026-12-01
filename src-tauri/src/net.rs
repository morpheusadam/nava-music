//! Network layer: one shared reqwest client honoring the active proxy profile,
//! local proxy auto-detection, health tests and automatic failover.
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};
use parking_lot::RwLock;
use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::settings::{ProxyKind, ProxyProfile, Settings};

pub const BROWSER_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.0.0";

/// Local ports probed by auto-detect, with the protocol we assume for each.
const LOCAL_PORTS: &[(u16, ProxyKind, &str)] = &[
    (10808, ProxyKind::Http, "v2rayN 10808"),
    (10809, ProxyKind::Http, "v2rayN 10809"),
    (10820, ProxyKind::Http, "Lane 10820"),
    (10821, ProxyKind::Socks5, "Lane 10821 (SOCKS5)"),
    (7890, ProxyKind::Http, "Clash 7890"),
    (1080, ProxyKind::Socks5, "SOCKS 1080"),
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyTest {
    pub id: String,
    pub ok: bool,
    pub latency_ms: u64,
    pub geo_ok: bool,
    /// A playable audio stream resolves through this exit (no YouTube bot-check).
    pub stream_ok: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxySwitched {
    pub name: String,
    pub message: String,
}

pub struct Net {
    settings: Arc<RwLock<Settings>>,
    client: RwLock<(String, reqwest::Client)>,
    failover_lock: tokio::sync::Mutex<()>,
    app: OnceLock<AppHandle>,
    /// Per-profile clients for metadata fallback (some exits stream but return empty browse pages).
    clients: RwLock<std::collections::HashMap<String, reqwest::Client>>,
    /// Profile that last returned real InnerTube browse content (in-memory).
    meta_pref: RwLock<Option<String>>,
}

fn profile_key(p: Option<&ProxyProfile>) -> String {
    p.and_then(|p| p.url()).unwrap_or_else(|| "direct".into())
}

pub fn build_client(profile: Option<&ProxyProfile>) -> reqwest::Client {
    let mut b = reqwest::Client::builder()
        .no_proxy()
        .user_agent(BROWSER_UA)
        .connect_timeout(Duration::from_secs(12))
        .pool_idle_timeout(Duration::from_secs(60))
        .gzip(true);
    if let Some(url) = profile.and_then(|p| p.url()) {
        // socks5h: let the proxy resolve host names (local DNS for YouTube hosts is often blocked or poisoned).
        let url = url.replacen("socks5://", "socks5h://", 1);
        match reqwest::Proxy::all(&url) {
            Ok(px) => b = b.proxy(px),
            Err(e) => tracing::error!("invalid proxy url {url}: {e}"),
        }
    }
    b.build().unwrap_or_else(|e| {
        tracing::error!("client build failed: {e}");
        reqwest::Client::new()
    })
}

impl Net {
    pub fn new(settings: Arc<RwLock<Settings>>) -> Self {
        let (key, client) = {
            let s = settings.read();
            let p = s.active_profile();
            (profile_key(p), build_client(p))
        };
        Self {
            settings,
            client: RwLock::new((key, client)),
            failover_lock: tokio::sync::Mutex::new(()),
            app: OnceLock::new(),
            clients: RwLock::new(Default::default()),
            meta_pref: RwLock::new(None),
        }
    }

    pub fn set_app(&self, app: AppHandle) {
        let _ = self.app.set(app);
    }

    /// Shared client for the active profile (rebuilt lazily when the profile changes).
    pub fn client(&self) -> reqwest::Client {
        let (key, profile) = {
            let s = self.settings.read();
            let p = s.active_profile().cloned();
            (profile_key(p.as_ref()), p)
        };
        {
            let c = self.client.read();
            if c.0 == key {
                return c.1.clone();
            }
        }
        let client = build_client(profile.as_ref());
        *self.client.write() = (key, client.clone());
        client
    }

    /// Active proxy URL (for yt-dlp and WebView `--proxy-server`).
    pub fn proxy_url(&self) -> Option<String> {
        self.settings.read().active_profile().and_then(|p| p.url())
    }

    pub fn active_name(&self) -> String {
        self.settings
            .read()
            .active_profile()
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "Direct".into())
    }

    /// Order of profiles to try for InnerTube metadata (browse/next): the profile that last
    /// returned content, then the active one, then the other proxy profiles (never "direct"
    /// unless it is active).
    pub fn meta_order(&self) -> Vec<ProxyProfile> {
        let s = self.settings.read();
        let pref = self.meta_pref.read().clone();
        let mut out: Vec<ProxyProfile> = vec![];
        let mut push = |p: &ProxyProfile| {
            if !out.iter().any(|o| o.id == p.id) {
                out.push(p.clone());
            }
        };
        if let Some(p) = pref.and_then(|id| s.proxies.iter().find(|p| p.id == id)) {
            push(p);
        }
        if let Some(p) = s.active_profile() {
            push(p);
        }
        for p in s.proxies.iter().filter(|p| p.kind != ProxyKind::Direct) {
            push(p);
        }
        out
    }

    pub fn set_meta_pref(&self, id: &str) {
        *self.meta_pref.write() = Some(id.to_string());
    }

    /// Cached client for a specific profile.
    pub fn client_for(&self, p: &ProxyProfile) -> reqwest::Client {
        let key = profile_key(Some(p));
        if let Some(c) = self.clients.read().get(&key) {
            return c.clone();
        }
        let c = build_client(Some(p));
        self.clients.write().insert(key, c.clone());
        c
    }

    #[allow(dead_code)]
    pub fn auto_failover(&self) -> bool {
        self.settings.read().auto_failover
    }

    /// Sends a request with retries/backoff and automatic proxy failover on connection errors.
    pub async fn send<F>(&self, build: F) -> Result<reqwest::Response>
    where
        F: Fn(&reqwest::Client) -> reqwest::RequestBuilder,
    {
        let mut last: Option<reqwest::Error> = None;
        for attempt in 0..3u32 {
            let client = self.client();
            match build(&client).send().await {
                Ok(r) => return Ok(r),
                Err(e) => {
                    let conn = e.is_connect() || e.is_timeout();
                    tracing::warn!("request failed (attempt {}): {}", attempt + 1, e);
                    last = Some(e);
                    if conn && attempt == 0 && self.settings.read().auto_failover {
                        if self.failover().await.is_some() {
                            continue;
                        }
                    }
                    tokio::time::sleep(Duration::from_millis(400 * u64::from(attempt + 1))).await;
                }
            }
        }
        let e = last.map(|e| e.to_string()).unwrap_or_default();
        Err(anyhow!("Network error via {}: {}", self.active_name(), e))
    }

    /// Tests the other profiles in order and switches to the first healthy one.
    pub async fn failover(&self) -> Option<ProxyProfile> {
        let before = self.settings.read().active_proxy.clone();
        let _g = self.failover_lock.lock().await;
        // Someone else already switched while we waited.
        if self.settings.read().active_proxy != before {
            return self.settings.read().active_profile().cloned();
        }
        let candidates: Vec<ProxyProfile> = {
            let s = self.settings.read();
            let idx = s.proxies.iter().position(|p| p.id == s.active_proxy).unwrap_or(0);
            let n = s.proxies.len();
            (1..=n)
                .map(|i| s.proxies[(idx + i) % n].clone())
                .filter(|p| p.id != s.active_proxy)
                .collect()
        };
        for p in candidates {
            let t = test_profile(&p).await;
            if t.ok && t.geo_ok && t.stream_ok {
                let msg = format!("Switched to {} - the previous proxy could not reach or stream YouTube", p.name);
                tracing::info!("{msg}");
                {
                    let mut s = self.settings.write();
                    s.active_proxy = p.id.clone();
                    s.save();
                }
                if let Some(app) = self.app.get() {
                    let _ = app.emit(
                        "proxy-switched",
                        ProxySwitched { name: p.name.clone(), message: msg },
                    );
                }
                return Some(p);
            }
        }
        tracing::warn!("failover: no healthy proxy profile found");
        None
    }
}

/// Latency + music.youtube.com availability through the given profile.
pub async fn test_profile(p: &ProxyProfile) -> ProxyTest {
    let client = build_client(Some(p));
    let start = Instant::now();
    let res = client
        .get("https://music.youtube.com/")
        .header("Accept-Language", "en-US,en;q=0.9")
        .timeout(Duration::from_secs(12))
        .send()
        .await;
    match res {
        Ok(resp) => {
            let latency = start.elapsed().as_millis() as u64;
            let status = resp.status();
            let final_url = resp.url().to_string();
            let body = resp.text().await.unwrap_or_default();
            let geo_ok = status.is_success()
                && !final_url.contains("coming-soon")
                && !final_url.contains("/unavailable")
                && !body.contains("isn't available in your country")
                && !body.contains("not available in your country");
            let (stream_ok, stream_err) = if geo_ok {
                match crate::player::probe_stream(&client, p.url()).await {
                    Ok(()) => (true, None),
                    Err(e) => (false, Some(if crate::player::is_bot_check(&e.to_string()) { "YouTube bot-check on this exit - streams blocked".to_string() } else { format!("Stream check failed: {e}") })),
                }
            } else {
                (false, None)
            };
            ProxyTest {
                id: p.id.clone(),
                ok: status.is_success() || status.is_redirection(),
                latency_ms: latency,
                geo_ok,
                stream_ok,
                error: if !geo_ok {
                    Some(format!("HTTP {status}, YouTube Music may be blocked on this exit"))
                } else {
                    stream_err
                },
            }
        }
        Err(e) => ProxyTest {
            id: p.id.clone(),
            ok: false,
            latency_ms: start.elapsed().as_millis() as u64,
            geo_ok: false,
            stream_ok: false,
            error: Some(short_err(&e)),
        },
    }
}

fn short_err(e: &reqwest::Error) -> String {
    if e.is_timeout() {
        "Timed out".into()
    } else if e.is_connect() {
        "Proxy unreachable".into()
    } else {
        e.to_string()
    }
}

/// Probes well-known local proxy ports (TCP connect only, fast).
pub async fn detect_local() -> Vec<ProxyProfile> {
    let mut found = vec![];
    for (port, kind, name) in LOCAL_PORTS {
        let addr = format!("127.0.0.1:{port}");
        let ok = matches!(
            tokio::time::timeout(Duration::from_millis(400), tokio::net::TcpStream::connect(&addr)).await,
            Ok(Ok(_))
        );
        if ok {
            found.push(ProxyProfile {
                id: format!("local-{port}"),
                name: (*name).to_string(),
                kind: kind.clone(),
                host: "127.0.0.1".into(),
                port: *port,
            });
        }
    }
    found
}

/// All known local profiles (used to seed the list even when a port is currently closed).
pub fn default_profiles() -> Vec<ProxyProfile> {
    LOCAL_PORTS
        .iter()
        .filter(|(p, _, _)| matches!(p, 10808 | 10820 | 10821))
        .map(|(port, kind, name)| ProxyProfile {
            id: format!("local-{port}"),
            name: (*name).to_string(),
            kind: kind.clone(),
            host: "127.0.0.1".into(),
            port: *port,
        })
        .collect()
}

/// Merges detected profiles into the settings list (no duplicates).
pub fn merge_profiles(s: &mut Settings, found: Vec<ProxyProfile>) {
    for p in found {
        if !s.proxies.iter().any(|x| x.id == p.id || (x.host == p.host && x.port == p.port && x.kind == p.kind)) {
            s.proxies.push(p);
        }
    }
    if !s.proxies.iter().any(|p| p.kind == ProxyKind::Direct) {
        s.proxies.push(ProxyProfile {
            id: "direct".into(),
            name: "Direct (no proxy)".into(),
            kind: ProxyKind::Direct,
            host: String::new(),
            port: 0,
        });
    }
    if s.active_profile().is_none() {
        if let Some(first) = s.proxies.first() {
            s.active_proxy = first.id.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls() {
        let p = ProxyProfile { id: "a".into(), name: "a".into(), kind: ProxyKind::Socks5, host: "127.0.0.1".into(), port: 10821 };
        assert_eq!(p.url().as_deref(), Some("socks5://127.0.0.1:10821"));
        let d = ProxyProfile { id: "d".into(), name: "d".into(), kind: ProxyKind::Direct, host: String::new(), port: 0 };
        assert!(d.url().is_none());
    }

    #[test]
    fn merge_adds_direct_and_active() {
        let mut s = Settings::default();
        merge_profiles(&mut s, default_profiles());
        assert!(s.proxies.iter().any(|p| p.kind == ProxyKind::Direct));
        assert_eq!(s.active_proxy, "local-10808");
        let n = s.proxies.len();
        merge_profiles(&mut s, default_profiles());
        assert_eq!(n, s.proxies.len());
    }
}
