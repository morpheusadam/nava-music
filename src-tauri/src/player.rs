//! Audio stream resolution: native InnerTube player (ANDROID_VR, IOS) first, yt-dlp fallback.
use std::time::Duration;

use anyhow::{anyhow, Result};
use serde_json::{json, Value};

use crate::net::Net;

#[derive(Debug, Clone)]
pub struct StreamInfo {
    pub url: String,
    pub itag: u32,
    pub mime: String,
    pub content_length: Option<u64>,
    pub headers: Vec<(String, String)>,
    pub source: &'static str,
    /// Proxy profile the URL was resolved through (stream URLs are IP-bound). None = active profile.
    pub via: Option<crate::settings::ProxyProfile>,
}

/// True when YouTube says the video itself cannot be played here (region/rights/removed), not a bot check.
pub fn is_unavailable(msg: &str) -> bool {
    let m = msg.to_ascii_lowercase();
    !is_bot_check(&m) && !m.contains("requested format") && (m.contains("unavailable") || m.contains("not available") || m.contains("blocked") || m.contains("private video") || m.contains("removed"))
}

/// deno makes yt-dlp's signature / n-challenge solving work (yt-dlp only enables deno by default).
pub fn deno_path() -> Option<std::path::PathBuf> {
    use std::sync::OnceLock;
    static P: OnceLock<Option<std::path::PathBuf>> = OnceLock::new();
    P.get_or_init(|| {
        let mut c: Vec<std::path::PathBuf> = std::env::var_os("PATH")
            .map(|p| std::env::split_paths(&p).map(|d| d.join("deno.exe")).collect())
            .unwrap_or_default();
        c.push("C:\\Tools\\deno\\deno.exe".into());
        if let Some(h) = dirs::home_dir() {
            c.push(h.join(".deno").join("bin").join("deno.exe"));
        }
        c.push(crate::paths::local_root().join("deno.exe"));
        c.into_iter().find(|p| p.is_file())
    })
    .clone()
}

/// Preferred itags for a quality preset.
pub fn itag_prefs(quality: &str) -> &'static [u32] {
    match quality {
        "saver" => &[249, 250, 251, 140],
        "high" => &[251, 140, 250, 249],
        _ => &[250, 251, 249, 140],
    }
}

fn ytdlp_format(quality: &str) -> &'static str {
    match quality {
        "saver" => "249/250/251/worstaudio[protocol^=http]/bestaudio[protocol^=http]/best[protocol^=http]",
        "high" => "251/140/250/bestaudio[protocol^=http]/best[protocol^=http]",
        _ => "250/251/249/bestaudio[protocol^=http]/best[protocol^=http]",
    }
}

struct NativeClient {
    name: &'static str,
    id: &'static str,
    version: &'static str,
    ua: &'static str,
    extra: fn() -> Value,
}

const CLIENTS: &[NativeClient] = &[
    NativeClient {
        name: "ANDROID_VR",
        id: "28",
        version: "1.65.10",
        ua: "com.google.android.apps.youtube.vr.oculus/1.65.10 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip",
        extra: || json!({ "deviceMake": "Oculus", "deviceModel": "Quest 3", "androidSdkVersion": 32, "osName": "Android", "osVersion": "12L" }),
    },
    NativeClient {
        name: "IOS",
        id: "5",
        version: "20.10.4",
        ua: "com.google.ios.youtube/20.10.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)",
        extra: || json!({ "deviceMake": "Apple", "deviceModel": "iPhone16,2", "osName": "iPhone", "osVersion": "18.3.2.22D82" }),
    },
];

/// Known-good public track used to check whether a proxy exit can actually stream.
pub const PROBE_ID: &str = "E8gmARGvPlI";
/// Warm-up video: public everywhere (no region lock), so every lane's warm-up loads the player.
pub const WARM_ID: &str = "jNQXAC9IVRw";

pub fn is_bot_check(msg: &str) -> bool {
    let m = msg.to_ascii_lowercase();
    m.contains("not a bot") || m.contains("sign in to confirm") || m.contains("http error 429")
}

/// Ok when a playable audio URL can be resolved through this client/proxy (native first, then yt-dlp).
pub async fn probe_stream(client: &reqwest::Client, proxy: Option<String>) -> Result<()> {
    let mut last = String::new();
    for c in CLIENTS {
        let r = async {
            let resp = player_request(client, c, PROBE_ID).send().await?;
            let v: Value = resp.json().await?;
            parse_player(&v, c, "saver")
        }
        .await;
        match r {
            Ok(_) => return Ok(()),
            Err(e) => last = e.to_string(),
        }
    }
    match ytdlp(proxy, PROBE_ID, "saver").await {
        Ok(_) => Ok(()),
        Err(e) => Err(anyhow!("{last}; {e}")),
    }
}

/// Resolved stream URLs, reused until shortly before they expire (key: video id + quality).
static URLS: parking_lot::Mutex<Option<std::collections::HashMap<String, (StreamInfo, std::time::Instant)>>> = parking_lot::const_mutex(None);
/// One resolve per track at a time: a second caller (pre-resolve vs play) waits and then hits the URL cache.
static LOCKS: parking_lot::Mutex<Option<std::collections::HashMap<String, std::sync::Arc<tokio::sync::Mutex<()>>>>> = parking_lot::const_mutex(None);

/// Upper bound of resolved stream URLs kept in memory (each is a few KB).
const URL_CAP: usize = 300;

fn url_key(video_id: &str, quality: &str) -> String {
    format!("{video_id}|{quality}")
}

/// Seconds until a googlevideo URL expires (its `expire=` parameter), minus a safety margin.
fn url_ttl(url: &str) -> Duration {
    let exp = url
        .split(['?', '&', '/'])
        .find_map(|p| p.strip_prefix("expire=").or_else(|| p.strip_prefix("expire/")))
        .and_then(|v| v.parse::<u64>().ok());
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    match exp {
        Some(e) if e > now + 600 => Duration::from_secs(e - now - 600),
        Some(_) => Duration::from_secs(0),
        None => Duration::from_secs(3 * 3600),
    }
}

pub fn cached_url(video_id: &str, quality: &str) -> Option<StreamInfo> {
    let mut g = URLS.lock();
    let m = g.get_or_insert_with(Default::default);
    let k = url_key(video_id, quality);
    match m.get(&k) {
        Some((s, until)) if *until > std::time::Instant::now() => Some(s.clone()),
        Some(_) => {
            m.remove(&k);
            None
        }
        None => None,
    }
}

pub fn forget_url(video_id: &str, quality: &str) {
    if let Some(m) = URLS.lock().as_mut() {
        m.remove(&url_key(video_id, quality));
    }
}

/// Foreground (user-started) resolves in flight: background pre-resolves wait for them to finish.
static FOREGROUND: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

struct FgGuard;
impl FgGuard {
    fn new() -> Self {
        FOREGROUND.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        FgGuard
    }
}
impl Drop for FgGuard {
    fn drop(&mut self) {
        FOREGROUND.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }
}

/// True while a user-started play is resolving (pre-resolves should not compete for the yt-dlp worker).
pub fn foreground_busy() -> bool {
    FOREGROUND.load(std::sync::atomic::Ordering::SeqCst) > 0
}

/// Resolves a stream URL: cached URL if still valid, else a race of every method (see `resolve_once`).
/// `allow_native = false` is the retry after a refused stream: it skips the cache and the native clients.
pub async fn resolve(net: &Net, video_id: &str, quality: &str, allow_native: bool) -> Result<StreamInfo> {
    let _fg = FgGuard::new();
    resolve_inner(net, video_id, quality, allow_native, false).await
}

/// Low-priority resolve for pre-resolving (next in queue, hovered card): never uses the late fallback lanes.
pub async fn resolve_background(net: &Net, video_id: &str, quality: &str) -> Result<StreamInfo> {
    resolve_inner(net, video_id, quality, true, true).await
}

async fn resolve_inner(net: &Net, video_id: &str, quality: &str, allow_native: bool, background: bool) -> Result<StreamInfo> {
    let lock = {
        let mut g = LOCKS.lock();
        let m = g.get_or_insert_with(Default::default);
        if m.len() > 256 {
            m.retain(|_, l| std::sync::Arc::strong_count(l) > 1); // bounded: drop idle per-track locks
        }
        m.entry(video_id.to_string()).or_default().clone()
    };
    let _held = lock.lock().await;
    if allow_native {
        if let Some(s) = cached_url(video_id, quality) {
            tracing::info!("resolved {video_id} from URL cache ({})", s.source);
            return Ok(s);
        }
    } else {
        forget_url(video_id, quality);
    }
    let s = resolve_once(net, video_id, quality, allow_native, background).await?;
    let ttl = url_ttl(&s.url);
    if !ttl.is_zero() {
        let mut g = URLS.lock();
        let m = g.get_or_insert_with(Default::default);
        if m.len() >= URL_CAP {
            let now = std::time::Instant::now();
            m.retain(|_, (_, until)| *until > now);
            while m.len() >= URL_CAP {
                let Some(k) = m.iter().min_by_key(|(_, (_, u))| *u).map(|(k, _)| k.clone()) else { break };
                m.remove(&k);
            }
        }
        m.insert(url_key(video_id, quality), (s.clone(), std::time::Instant::now() + ttl));
    }
    Ok(s)
}

type Attempt<'a> = std::pin::Pin<Box<dyn std::future::Future<Output = (String, Result<StreamInfo>)> + Send + 'a>>;

fn lanes(net: &Net) -> Vec<Option<crate::settings::ProxyProfile>> {
    let active = net.proxy_url();
    let mut lanes: Vec<Option<crate::settings::ProxyProfile>> = vec![None];
    for p in net.meta_order() {
        if p.url() != active && !lanes.iter().flatten().any(|o| o.url() == p.url()) {
            lanes.push(Some(p));
        }
    }
    lanes
}

fn ytdlp_attempt<'a>(net: &'a Net, lane: Option<crate::settings::ProxyProfile>, video_id: &'a str, quality: &'a str, cookies: bool) -> Attempt<'a> {
    Box::pin(async move {
        let name = lane.as_ref().map_or_else(|| net.active_name(), |p| p.name.clone());
        let label = format!("yt-dlp{} via {name}", if cookies { " (cookies)" } else { "" });
        let px = lane.as_ref().map_or_else(|| net.proxy_url(), |p| p.url());
        let secs = if cookies { 14 } else { 9 };
        let r = match tokio::time::timeout(Duration::from_secs(secs), ytdlp_run(px, video_id, quality, cookies)).await {
            Ok(Ok(mut s)) => {
                s.via = lane;
                Ok(s)
            }
            Ok(Err(e)) => Err(e),
            Err(_) => Err(anyhow!("timed out after {secs} s")),
        };
        (label, r)
    })
}

/// Range probe shaped like the first real chunk (googlevideo answers tiny ranges but refuses big ones without a PO token).
/// Only the status line is read; the body is dropped. Native URLs often resolve in 0.5 s and are then refused (403).
async fn probe_url(net: &Net, lane: Option<&reqwest::Client>, s: StreamInfo) -> Result<StreamInfo> {
    let t = std::time::Instant::now();
    let build = |cl: &reqwest::Client| {
        let mut rq = cl.get(&s.url).header("Range", format!("bytes=0-{}", crate::cache::CHUNK - 1));
        for (k, v) in &s.headers {
            rq = rq.header(k.as_str(), v.as_str());
        }
        rq
    };
    let send = async {
        match lane {
            Some(cl) => build(cl).send().await.map_err(anyhow::Error::from),
            None => net.send(build).await,
        }
    };
    let r = tokio::time::timeout(Duration::from_secs(4), send).await.map_err(|_| anyhow!("stream probe timed out"))??;
    let st = r.status();
    tracing::debug!("probe {} itag {}: HTTP {} in {} ms", s.source, s.itag, st.as_u16(), t.elapsed().as_millis());
    if st.is_success() {
        Ok(s)
    } else {
        Err(anyhow!("stream refused (HTTP {})", st.as_u16()))
    }
}

/// Warms the yt-dlp worker: starts it, then one extraction per stream lane with the exact format and options real
/// plays use (instances are pooled per lane / cookies / format), plus the cookie path when signed in.
/// Called at startup and when the window gets focus after the worker idled out.
pub fn warm(net: std::sync::Arc<Net>, quality: String) {
    static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if BUSY.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        if crate::ytworker::ensure_started().await {
            let t = std::time::Instant::now();
            let (early, _) = split_lanes(&lanes(&net), &net, &[]);
            let mut jobs: Vec<Attempt<'_>> = early.iter().map(|l| ytdlp_attempt(&net, l.clone(), WARM_ID, &quality, false)).collect();
            if crate::auth::ytdlp_cookies().is_some() {
                if let Some(l) = early.first() {
                    jobs.push(ytdlp_attempt(&net, l.clone(), WARM_ID, &quality, true));
                }
            }
            let rs = futures_util::future::join_all(jobs).await;
            let ok = rs.iter().filter(|(_, r)| r.is_ok()).count();
            tracing::info!("yt-dlp worker warm-up: {ok}/{} lanes ok in {} ms", rs.len(), t.elapsed().as_millis());
        }
        BUSY.store(false, std::sync::atomic::Ordering::SeqCst);
    });
}

/// Lanes that recently answered a signed-out request with a bot check are demoted for a few minutes.
static BOT_LANES: parking_lot::Mutex<Option<std::collections::HashMap<String, std::time::Instant>>> = parking_lot::const_mutex(None);
/// A late lane (v2rayN 10808) won within this window: start it with stage 1 (the stream lanes' exits are
/// region-blocked or bot-flagged for some tracks, and waiting 4 s for them costs every such play).
static LATE_WON: parking_lot::Mutex<Option<std::time::Instant>> = parking_lot::const_mutex(None);
const LATE_WON_SECS: u64 = 600;
/// The account-cookie path won last time: start it together with stage 1 instead of after 2.5 s.
static COOKIES_WON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Per native client: consecutive failures and when the last one happened (a client that keeps failing is
/// skipped for a while instead of costing two requests per lane on every track).
static NATIVE_FAILS: parking_lot::Mutex<Option<std::collections::HashMap<&'static str, (u32, std::time::Instant)>>> = parking_lot::const_mutex(None);

/// Start of the cookie stage when the signed-out attempts have not answered yet.
const COOKIE_DELAY_MS: u64 = 2500;
/// Start of the late fallback lanes (v2rayN 10808 and recently bot-flagged exits) when nothing has worked yet.
const LATE_DELAY_MS: u64 = 4000;
const NATIVE_SKIP_AFTER: u32 = 4;
const NATIVE_RETRY_SECS: u64 = 600;

fn lane_key(lane: &Option<crate::settings::ProxyProfile>, net: &Net) -> String {
    lane.as_ref().map_or_else(|| net.proxy_url().unwrap_or_default(), |p| p.url().unwrap_or_default())
}

/// v2rayN's default port: its exit is bot-flagged by YouTube for streams, so it is only a late fallback.
fn is_late_port(url: &str) -> bool {
    url.trim_end_matches('/').ends_with(":10808")
}

/// Splits lanes into (early, late). Late = port 10808 or a lane that bot-checked in the last 5 minutes.
/// When every lane is late, they all become early (nothing better to try first).
fn split_lanes(lanes: &[Option<crate::settings::ProxyProfile>], net: &Net, flagged: &[String]) -> (Vec<Option<crate::settings::ProxyProfile>>, Vec<Option<crate::settings::ProxyProfile>>) {
    let (late, early): (Vec<_>, Vec<_>) = lanes.iter().cloned().partition(|l| {
        let k = lane_key(l, net);
        is_late_port(&k) || flagged.contains(&k)
    });
    if early.is_empty() {
        (late, vec![])
    } else {
        (early, late)
    }
}

fn native_enabled(c: &NativeClient) -> bool {
    let g = NATIVE_FAILS.lock();
    match g.as_ref().and_then(|m| m.get(c.name)) {
        Some((n, at)) if *n >= NATIVE_SKIP_AFTER => at.elapsed() >= Duration::from_secs(NATIVE_RETRY_SECS),
        _ => true,
    }
}

fn native_result(c: &NativeClient, ok: bool) {
    let mut g = NATIVE_FAILS.lock();
    let m = g.get_or_insert_with(Default::default);
    if ok {
        m.remove(c.name);
    } else {
        let e = m.entry(c.name).or_insert((0, std::time::Instant::now()));
        e.0 += 1;
        e.1 = std::time::Instant::now();
        if e.0 == NATIVE_SKIP_AFTER {
            tracing::info!("{} keeps failing; skipping it for {} min", c.name, NATIVE_RETRY_SECS / 60);
        }
    }
}

fn native_attempt<'a>(net: &'a Net, lane: Option<crate::settings::ProxyProfile>, c: &'static NativeClient, video_id: &'a str, quality: &'a str) -> Attempt<'a> {
    Box::pin(async move {
        let name = lane.as_ref().map_or_else(|| net.active_name(), |p| p.name.clone());
        let cl = lane.as_ref().map(|p| net.client_for(p));
        let work = async {
            let mut s = match &cl {
                Some(cl) => parse_player(&player_request(cl, c, video_id).send().await?.json::<Value>().await?, c, quality)?,
                None => native(net, c, video_id, quality).await?,
            };
            s.via = lane.clone();
            probe_url(net, cl.as_ref(), s).await
        };
        let r = match tokio::time::timeout(Duration::from_secs(8), work).await {
            Ok(r) => r,
            Err(_) => Err(anyhow!("timed out after 8 s")),
        };
        native_result(c, r.is_ok());
        (format!("{} via {name}", c.name), r)
    })
}

/// Races the ways to get a URL and takes the first that works (the rest are cancelled, yt-dlp processes killed):
/// 1. early lanes (the stream lanes, e.g. 10820/10821): yt-dlp signed out + the native players that still work;
/// 2. yt-dlp with the account cookies on the early lanes, when stage 1 has all failed or after 2.5 s;
/// 3. late lanes (v2rayN 10808, recently bot-flagged exits), only when everything above failed or after 4 s.
///    Late lanes also start at once when a stream lane reports the video unavailable (region block on that exit)
///    or when a late lane won in the last 10 min. Background requests use them only on such a region block.
async fn resolve_once(net: &Net, video_id: &str, quality: &str, allow_native: bool, background: bool) -> Result<StreamInfo> {
    use futures_util::stream::{FuturesUnordered, StreamExt};
    let t0 = std::time::Instant::now();
    let lanes = lanes(net);
    let mut futs: FuturesUnordered<Attempt<'_>> = FuturesUnordered::new();
    let flagged: Vec<String> = {
        let mut g = BOT_LANES.lock();
        let m = g.get_or_insert_with(Default::default);
        m.retain(|_, t| t.elapsed() < Duration::from_secs(300));
        m.keys().cloned().collect()
    };
    let (early, late) = split_lanes(&lanes, net, &flagged);
    for lane in &early {
        futs.push(ytdlp_attempt(net, lane.clone(), video_id, quality, false));
    }
    if allow_native {
        for c in CLIENTS.iter().filter(|c| native_enabled(c)) {
            for lane in &early {
                futs.push(native_attempt(net, lane.clone(), c, video_id, quality));
            }
        }
    }
    let has_cookies = crate::auth::ytdlp_cookies().is_some();
    let mut cookies_started = !has_cookies;
    let late_recent = LATE_WON.lock().is_some_and(|t| t.elapsed() < Duration::from_secs(LATE_WON_SECS));
    let mut late_started = late.is_empty() || background;
    // Actually launched (background requests skip the timed late stage but still use it on a region block).
    let mut late_launched = late.is_empty();
    if !late_started && late_recent {
        late_started = true;
        late_launched = true;
        tracing::info!("{video_id}: late lanes won recently, racing them from the start");
        futs.extend(late.iter().map(|l| ytdlp_attempt(net, l.clone(), video_id, quality, has_cookies)));
    }
    let cookies_first = COOKIES_WON.load(std::sync::atomic::Ordering::Relaxed);
    let cookie_timer = tokio::time::sleep(Duration::from_millis(if cookies_first { 0 } else { COOKIE_DELAY_MS }));
    let late_timer = tokio::time::sleep(Duration::from_millis(LATE_DELAY_MS));
    tokio::pin!(cookie_timer, late_timer);
    let start_cookies = || early.iter().map(|l| ytdlp_attempt(net, l.clone(), video_id, quality, true)).collect::<Vec<_>>();
    let start_late = || {
        tracing::info!("{video_id}: starting late fallback lanes after {} ms", t0.elapsed().as_millis());
        late.iter().map(|l| ytdlp_attempt(net, l.clone(), video_id, quality, has_cookies)).collect::<Vec<_>>()
    };
    let mut errs: Vec<String> = vec![];
    loop {
        if futs.is_empty() {
            if !cookies_started {
                cookies_started = true;
                futs.extend(start_cookies());
            } else if !late_started {
                late_started = true;
                late_launched = true;
                futs.extend(start_late());
            } else {
                break;
            }
        }
        tokio::select! {
            r = futs.next() => match r {
                Some((label, Ok(s))) => {
                    COOKIES_WON.store(label.contains("cookies"), std::sync::atomic::Ordering::Relaxed);
                    let late_won = late.iter().any(|l| label.ends_with(&format!(" via {}", l.as_ref().map_or_else(|| net.active_name(), |p| p.name.clone()))));
                    *LATE_WON.lock() = late_won.then(std::time::Instant::now);
                    tracing::info!("resolved {video_id} via {label} itag {} in {} ms{}", s.itag, t0.elapsed().as_millis(), if background { " (background)" } else { "" });
                    return Ok(s);
                }
                Some((label, Err(e))) => {
                    tracing::warn!("{label} failed for {video_id}: {e}");
                    if label.starts_with("yt-dlp via ") && is_bot_check(&e.to_string()) {
                        let name = &label["yt-dlp via ".len()..];
                        if let Some(l) = lanes.iter().find(|l| l.as_ref().map_or_else(|| net.active_name(), |p| p.name.clone()) == name) {
                            BOT_LANES.lock().get_or_insert_with(Default::default).insert(lane_key(l, net), std::time::Instant::now());
                        }
                    }
                    // Region block on a stream lane's exit: the account cookies will not help there, but another
                    // exit may play it. Start the late lanes now (background too: they would fail otherwise).
                    if !late_launched && label.starts_with("yt-dlp") && is_unavailable(&e.to_string()) {
                        late_started = true;
                        late_launched = true;
                        tracing::info!("{video_id}: unavailable on {label}, starting late lanes after {} ms", t0.elapsed().as_millis());
                        futs.extend(late.iter().map(|l| ytdlp_attempt(net, l.clone(), video_id, quality, has_cookies)));
                    }
                    errs.push(e.to_string());
                }
                None => {}
            },
            _ = &mut cookie_timer, if !cookies_started => {
                cookies_started = true;
                futs.extend(start_cookies());
            }
            _ = &mut late_timer, if !late_started => {
                late_started = true;
                late_launched = true;
                futs.extend(start_late());
            }
        }
    }
    tracing::warn!("all stream methods failed for {video_id} after {} ms", t0.elapsed().as_millis());
    // "Unavailable" only when no lane got past the bot check (otherwise it may just be one exit's region).
    let unavailable = errs.iter().filter(|e| is_unavailable(e)).count();
    let bot = errs.iter().filter(|e| is_bot_check(e)).count();
    if unavailable > 0 && bot == 0 {
        return Err(anyhow!(errs.into_iter().find(|e| is_unavailable(e)).unwrap_or_default()));
    }
    if bot > 0 {
        return Err(anyhow!("YouTube asked every proxy exit to sign in (bot check). Try again in a minute or switch proxy in Settings > Network."));
    }
    Err(anyhow!(errs.pop().unwrap_or_else(|| "no stream method worked".into())))
}

async fn native(net: &Net, c: &NativeClient, video_id: &str, quality: &str) -> Result<StreamInfo> {
    let r = net.send(|cl| player_request(cl, c, video_id)).await?;
    let v: Value = r.json().await?;
    parse_player(&v, c, quality)
}

fn player_request(cl: &reqwest::Client, c: &NativeClient, video_id: &str) -> reqwest::RequestBuilder {
    let mut client = json!({ "clientName": c.name, "clientVersion": c.version, "hl": "en", "gl": "US", "userAgent": c.ua });
    if let (Some(obj), Value::Object(extra)) = (client.as_object_mut(), (c.extra)()) {
        obj.extend(extra);
    }
    let body = json!({
        "context": { "client": client },
        "videoId": video_id,
        "contentCheckOk": true,
        "racyCheckOk": true,
        "playbackContext": { "contentPlaybackContext": { "html5Preference": "HTML5_PREF_WANTS" } }
    });
    cl.post("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
        .header("User-Agent", c.ua)
        .header("X-YouTube-Client-Name", c.id)
        .header("X-YouTube-Client-Version", c.version)
        .header("Origin", "https://www.youtube.com")
        .timeout(Duration::from_secs(20))
        .json(&body)
}

fn parse_player(v: &Value, c: &NativeClient, quality: &str) -> Result<StreamInfo> {
    let status = v.pointer("/playabilityStatus/status").and_then(Value::as_str).unwrap_or("");
    if status != "OK" {
        let reason = v.pointer("/playabilityStatus/reason").and_then(Value::as_str).unwrap_or(status);
        return Err(anyhow!("not playable: {reason}"));
    }
    let formats = v.pointer("/streamingData/adaptiveFormats").and_then(Value::as_array).ok_or_else(|| anyhow!("no adaptiveFormats"))?;
    let audio: Vec<&Value> = formats
        .iter()
        .filter(|f| f.get("mimeType").and_then(Value::as_str).is_some_and(|m| m.starts_with("audio/")))
        .filter(|f| f.get("url").and_then(Value::as_str).is_some())
        .collect();
    let pick = itag_prefs(quality)
        .iter()
        .find_map(|want| audio.iter().find(|f| f.get("itag").and_then(Value::as_u64) == Some(u64::from(*want))))
        .or_else(|| audio.iter().max_by_key(|f| f.get("bitrate").and_then(Value::as_u64).unwrap_or(0)))
        .ok_or_else(|| anyhow!("no direct audio formats"))?;
    let mime = pick.get("mimeType").and_then(Value::as_str).unwrap_or("audio/webm").split(';').next().unwrap_or("audio/webm").to_string();
    Ok(StreamInfo {
        url: pick.get("url").and_then(Value::as_str).unwrap_or_default().to_string(),
        itag: pick.get("itag").and_then(Value::as_u64).unwrap_or(0) as u32,
        mime,
        content_length: pick.get("contentLength").and_then(Value::as_str).and_then(|s| s.parse().ok()),
        headers: vec![("User-Agent".into(), c.ua.into())],
        source: "native",
        via: None,
    })
}

pub fn hidden_command(program: &str) -> tokio::process::Command {
    let mut cmd = tokio::process::Command::new(program);
    #[cfg(windows)]
    {
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd.kill_on_drop(true);
    cmd
}

async fn ytdlp(proxy: Option<String>, video_id: &str, quality: &str) -> Result<StreamInfo> {
    if crate::auth::ytdlp_cookies().is_some() {
        match ytdlp_run(proxy.clone(), video_id, quality, true).await {
            Ok(s) => return Ok(s),
            Err(e) => tracing::warn!("yt-dlp with account cookies failed ({e}); retrying signed out"),
        }
    }
    ytdlp_run(proxy, video_id, quality, false).await
}

async fn ytdlp_run(proxy: Option<String>, video_id: &str, quality: &str, with_cookies: bool) -> Result<StreamInfo> {
    // Signed in, only the TV client works without a PO token: asking for it alone saves 2-5 s per resolve.
    let ea = with_cookies.then(|| json!({ "youtube": { "player_client": ["tv_samsung"] } }));
    if crate::ytworker::usable() {
        let ck = if with_cookies { crate::auth::ytdlp_cookies() } else { None };
        if with_cookies && ck.is_none() {
            return Err(anyhow!("no account cookies"));
        }
        match crate::ytworker::extract(proxy.as_deref(), video_id, ytdlp_format(quality), ck.as_deref(), ea.clone()).await {
            Ok(v) => return ytdlp_info(&v),
            Err(e) if crate::ytworker::usable() => return Err(e),
            Err(e) => tracing::warn!("yt-dlp worker failed to start ({e}); using the yt-dlp command"),
        }
    }
    let mut cmd = hidden_command("yt-dlp");
    cmd.args(["-j", "--no-warnings", "--no-playlist", "-f", ytdlp_format(quality)]);
    if with_cookies {
        cmd.args(["--extractor-args", "youtube:player_client=tv_samsung"]);
    }
    if let Some(p) = &proxy {
        cmd.args(["--proxy", p]);
    }
    // Account cookies go through a temp Netscape file that is deleted when this function returns.
    let _ck = if with_cookies {
        crate::auth::ytdlp_cookies().map(|h| {
            let t = crate::browser_signin::temp_cookie_path();
            let _ = std::fs::write(&t.0, crate::browser_signin::to_netscape(&h));
            t
        })
    } else {
        None
    };
    if let Some(t) = &_ck {
        cmd.arg("--cookies").arg(&t.0);
    }
    if let Some(d) = deno_path() {
        cmd.arg("--js-runtimes").arg(format!("deno:{}", d.display()));
    }
    if let Some(b) = dirs::home_dir().map(|h| h.join(".bun").join("bin").join("bun.exe")).filter(|p| p.is_file()) {
        cmd.arg("--js-runtimes").arg(format!("bun:{}", b.display()));
    }
    cmd.arg(format!("https://music.youtube.com/watch?v={video_id}"));
    let out = tokio::time::timeout(Duration::from_secs(40), cmd.output())
        .await
        .map_err(|_| anyhow!("yt-dlp timed out"))?
        .map_err(|e| anyhow!("yt-dlp not available: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(anyhow!("yt-dlp failed: {}", err.lines().last().unwrap_or("unknown error")));
    }
    let v: Value = serde_json::from_slice(&out.stdout)?;
    ytdlp_info(&v)
}

fn ytdlp_info(v: &Value) -> Result<StreamInfo> {
    let url = v.get("url").and_then(Value::as_str).ok_or_else(|| anyhow!("yt-dlp gave no url"))?.to_string();
    let ext = v.get("ext").and_then(Value::as_str).unwrap_or("webm");
    let mime = if ext == "m4a" || ext == "mp4" { "audio/mp4" } else { "audio/webm" }.to_string();
    let headers = v
        .get("http_headers")
        .or_else(|| v.get("headers"))
        .and_then(Value::as_object)
        .map(|m| m.iter().filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string()))).collect())
        .unwrap_or_default();
    Ok(StreamInfo {
        url,
        itag: v.get("format_id").and_then(Value::as_str).and_then(|s| s.parse().ok()).unwrap_or(0),
        mime,
        content_length: v.get("filesize").and_then(Value::as_u64),
        headers,
        source: "yt-dlp",
        via: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefs() {
        assert_eq!(itag_prefs("saver")[0], 249);
        assert_eq!(itag_prefs("normal")[0], 250);
        assert_eq!(itag_prefs("high")[0], 251);
    }

    #[test]
    fn late_lanes() {
        assert!(is_late_port("http://127.0.0.1:10808"));
        assert!(is_late_port("socks5h://127.0.0.1:10808/"));
        assert!(!is_late_port("http://127.0.0.1:10820"));
        assert!(!is_late_port("socks5h://127.0.0.1:10821"));
        assert!(!is_late_port("http://127.0.0.1:108080"));
    }
}
