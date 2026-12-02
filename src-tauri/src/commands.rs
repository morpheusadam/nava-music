//! Tauri commands exposed to the frontend. Errors are friendly strings.
use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, State};

use crate::auth::{AuthStatus, DeviceCode};
use crate::cache::CacheStats;
use crate::downloads::DownloadItem;
use crate::innertube::{ArtistPage, Collection, Item, Section};
use crate::lyrics::Lyrics;
use crate::media::{self, NowPlaying};
use crate::net::{self, ProxyTest};
use crate::settings::{ProxyProfile, Settings};
use crate::state::AppState;
use crate::webwin;

type S<'a> = State<'a, Arc<AppState>>;
type R<T> = Result<T, String>;

fn e<E: std::fmt::Display>(err: E) -> String {
    err.to_string()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bootstrap {
    pub base: String,
    pub token: String,
    pub settings: Settings,
    pub auth: AuthStatus,
    pub has_client_secret: bool,
    pub version: String,
}

#[tauri::command]
pub fn bootstrap(st: S<'_>) -> Bootstrap {
    Bootstrap {
        base: st.loopback_base(),
        token: st.token.clone(),
        settings: st.settings.read().clone(),
        auth: st.auth.status(),
        has_client_secret: st.auth.has_client_secret(),
        version: env!("CARGO_PKG_VERSION").into(),
    }
}

/// Drops disliked (blocked) songs and marks the cached ones.
fn mark_cached(st: &AppState, items: &mut Vec<Item>) {
    let blocked = st.library.blocked_set();
    if !blocked.is_empty() {
        items.retain(|i| !i.video_id.as_ref().is_some_and(|v| blocked.contains(v)));
    }
    let ids: Vec<String> = items.iter().filter_map(|i| i.video_id.clone()).collect();
    let cached = st.cache.cached_ids(&ids);
    for i in items.iter_mut() {
        i.cached = i.video_id.as_ref().is_some_and(|v| cached.contains(v));
    }
}

fn mark_sections(st: &AppState, secs: &mut [Section]) {
    for s in secs.iter_mut() {
        mark_cached(st, &mut s.items);
    }
}

#[tauri::command]
pub async fn search(st: S<'_>, query: String, filter: Option<String>) -> R<Vec<Section>> {
    // Local files matching the query come first (they work offline too).
    let local = st.library.tracks(Some(&query), 12);
    let mut r = match st.yt.search(&query, filter.as_deref()).await {
        Ok(r) => r,
        Err(err) if !local.is_empty() => {
            tracing::warn!("online search failed, showing local results only: {err:#}");
            vec![]
        }
        Err(err) => return Err(e(err)),
    };
    mark_sections(&st, &mut r);
    if !local.is_empty() && filter.as_deref().map_or(true, |f| f.is_empty() || f == "songs") {
        r.insert(0, Section { title: "Local files".into(), layout: "list".into(), items: local });
    }
    Ok(r)
}

#[tauri::command]
pub async fn search_suggestions(st: S<'_>, query: String) -> R<Vec<String>> {
    st.yt.suggestions(&query).await.map_err(e)
}

#[tauri::command]
pub async fn home(st: S<'_>) -> R<Vec<Section>> {
    let mut r = st.yt.home().await.map_err(e)?;
    mark_sections(&st, &mut r);
    Ok(r)
}

/// Home feed with mood chips and the signed-in account name; params = a chip's filter.
#[tauri::command]
pub async fn home_feed(st: S<'_>, params: Option<String>) -> R<crate::innertube::HomeFeed> {
    let mut r = st.yt.home_feed(params.as_deref()).await.map_err(e)?;
    mark_sections(&st, &mut r.sections);
    Ok(r)
}

/// Next page of the Home feed (infinite scroll).
#[tauri::command]
pub async fn home_more(st: S<'_>, token: String) -> R<crate::innertube::HomePage> {
    let mut r = st.yt.home_more(&token).await.map_err(e)?;
    mark_sections(&st, &mut r.sections);
    Ok(r)
}

#[tauri::command]
pub fn unavailable_ids(st: S<'_>) -> Vec<String> {
    st.cache.unavailable_ids()
}

#[tauri::command]
pub fn clear_unavailable(st: S<'_>, id: String) {
    st.cache.clear_unavailable(&id);
}

#[tauri::command]
pub async fn browse_feed(st: S<'_>, id: String) -> R<Vec<Section>> {
    if !matches!(id.as_str(), "FEmusic_charts" | "FEmusic_moods_and_genres" | "FEmusic_new_releases") {
        return Err("unknown feed".into());
    }
    let mut r = st.yt.feed(&id).await.map_err(e)?;
    mark_sections(&st, &mut r);
    Ok(r)
}

#[tauri::command]
pub async fn explore(st: S<'_>) -> R<Vec<Section>> {
    let mut r = st.yt.explore().await.map_err(e)?;
    mark_sections(&st, &mut r);
    Ok(r)
}

#[tauri::command]
pub async fn album(st: S<'_>, id: String) -> R<Collection> {
    let mut c = st.yt.album(&id).await.map_err(e)?;
    mark_cached(&st, &mut c.tracks);
    Ok(c)
}

#[tauri::command]
pub async fn playlist(st: S<'_>, id: String) -> R<Collection> {
    let mut c = st.yt.playlist(&id).await.map_err(e)?;
    mark_cached(&st, &mut c.tracks);
    Ok(c)
}

#[tauri::command]
pub async fn artist(st: S<'_>, id: String) -> R<ArtistPage> {
    let mut a = st.yt.artist(&id).await.map_err(e)?;
    mark_sections(&st, &mut a.sections);
    Ok(a)
}

#[tauri::command]
pub async fn up_next(st: S<'_>, video_id: String, playlist_id: Option<String>) -> R<Vec<Item>> {
    let mut r = st.yt.next(&video_id, playlist_id.as_deref()).await.map_err(e)?;
    mark_cached(&st, &mut r);
    Ok(r)
}

#[tauri::command]
pub async fn lyrics(st: S<'_>, video_id: Option<String>, title: String, artist: String, album: String, duration: Option<u32>) -> R<Lyrics> {
    let key = video_id.as_deref().map(|v| format!("lyrics:{v}"));
    if let Some(k) = &key {
        if let Some(l) = st.cache.kv_get(k).and_then(|j| serde_json::from_str::<Lyrics>(&j).ok()) {
            return Ok(l);
        }
    }
    // LRCLIB (synced, tolerant matching) -> YouTube Music's own lyrics -> nothing.
    let mut out = match crate::lyrics::lrclib(&st.net, &title, &artist, &album, duration).await {
        Ok(Some(l)) => Some(l),
        Ok(None) => None,
        Err(err) => {
            tracing::warn!("LRCLIB lyrics failed: {err:#}");
            None
        }
    };
    if out.is_none() {
        if let Some(v) = video_id.as_ref().filter(|v| !crate::library::is_local(v)) {
            match st.yt.lyrics(v).await {
                Ok(Some(plain)) => {
                    out = Some(Lyrics { synced: None, plain: Some(plain), lines: vec![], source: "youtube".into() })
                }
                Ok(None) => {}
                Err(err) => tracing::warn!("YouTube lyrics failed: {err:#}"),
            }
        }
    }
    let found = out.is_some();
    let l = out.unwrap_or_default();
    if let (Some(k), true) = (&key, found) {
        if let Ok(j) = serde_json::to_string(&l) {
            st.cache.kv_set(k, &j);
        }
    }
    Ok(l)
}

/// Persian (or other target) translation of lyric lines, cached per track.
/// Chain: Gemini (own keys in Credential Manager, optionally Dualyrics' keys) -> Google Translate -> error.
#[tauri::command]
pub async fn lyrics_translate(st: S<'_>, video_id: Option<String>, lines: Vec<String>, target: Option<String>, title: Option<String>, artist: Option<String>, force: Option<bool>) -> R<crate::translate::Translated> {
    let target = target.unwrap_or_else(|| "fa".into());
    let key = video_id.as_deref().map(|v| format!("tr2:{target}:{v}"));
    if let (Some(k), false) = (&key, force.unwrap_or(false)) {
        if let Some(t) = st.cache.kv_get(k).and_then(|j| serde_json::from_str::<crate::translate::Translated>(&j).ok()) {
            if t.lines.len() == lines.len() || t.lines.is_empty() {
                return Ok(t);
            }
        }
    }
    let use_dl = st.settings.read().lyrics_use_dualyrics;
    let t = crate::translate::translate(&st.net, &lines, &target, title.as_deref().unwrap_or(""), artist.as_deref().unwrap_or(""), use_dl).await.map_err(e)?;
    if let Some(k) = &key {
        if let Ok(j) = serde_json::to_string(&t) {
            st.cache.kv_set(k, &j);
        }
    }
    Ok(t)
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GeminiStatus {
    pub own_keys: Vec<String>,
    pub dualyrics_keys: usize,
    pub use_dualyrics: bool,
}

/// Masked view of the configured Gemini keys (the keys themselves never leave the backend).
#[tauri::command]
pub fn gemini_status(st: S<'_>) -> GeminiStatus {
    GeminiStatus {
        own_keys: crate::translate::own_keys().iter().map(|k| crate::translate::mask(k)).collect(),
        dualyrics_keys: crate::translate::dualyrics_keys().len(),
        use_dualyrics: st.settings.read().lyrics_use_dualyrics,
    }
}

/// Stores Gemini API keys (one per line) in Windows Credential Manager. Empty text removes them.
#[tauri::command]
pub fn gemini_keys_set(st: S<'_>, keys: String) -> R<GeminiStatus> {
    crate::translate::set_own_keys(&keys).map_err(e)?;
    Ok(gemini_status(st))
}

#[tauri::command]
pub fn gemini_keys_clear(st: S<'_>) -> GeminiStatus {
    crate::translate::clear_own_keys();
    gemini_status(st)
}

#[derive(serde::Serialize)]
pub struct KeyTest {
    pub key: String,
    pub ok: bool,
    pub message: String,
}

#[tauri::command]
pub async fn gemini_test(st: S<'_>) -> R<Vec<KeyTest>> {
    let use_dl = st.settings.read().lyrics_use_dualyrics;
    let keys = crate::translate::keys(use_dl);
    if keys.is_empty() {
        return Err("No Gemini key yet: paste your free key from aistudio.google.com/apikey".into());
    }
    Ok(crate::translate::test_keys(&st.net, &keys).await.into_iter().map(|(key, ok, message)| KeyTest { key, ok, message }).collect())
}

/// Records metadata and returns the loopback stream URL for a track.
#[tauri::command]
pub fn prepare_track(st: S<'_>, item: Item) -> R<String> {
    let id = item.video_id.clone().ok_or("track has no video id")?;
    if let Some(hex) = id.strip_prefix(crate::library::PREFIX) {
        if st.library.path(hex).is_none() {
            return Err("This local file is no longer in your music folders (rescan in Settings).".into());
        }
        return Ok(format!("{}/local/{}?t={}", st.loopback_base(), hex, st.token));
    }
    if let Some(uuid) = id.strip_prefix(crate::radio::PREFIX) {
        crate::radio::on_play(st.inner().clone(), uuid.to_string());
        return Ok(format!("{}/radio/{}?t={}", st.loopback_base(), uuid, st.token));
    }
    if id.starts_with(crate::subsonic::PREFIX) {
        let (sid, song) = crate::subsonic::split(&id).ok_or("bad server track id")?;
        if crate::subsonic::find(&st, sid).is_none() {
            return Err("This server was removed in Settings > Servers.".into());
        }
        return Ok(format!("{}/srv/{}/{}?t={}", st.loopback_base(), sid, urlencoding::encode(song), st.token));
    }
    st.cache.upsert_meta(&item);
    Ok(format!("{}/audio/{}?t={}", st.loopback_base(), id, st.token))
}

/// Resolves a track's stream URL in the background (hover / card play / queue look-ahead).
#[tauri::command]
pub fn preresolve(st: S<'_>, item: Item) -> R<()> {
    let Some(id) = item.video_id.clone() else { return Ok(()) };
    if crate::library::is_local(&id) || st.settings.read().performance.low_resource {
        return Ok(()); // Low resource mode: no speculative resolves
    }
    st.cache.upsert_meta(&item);
    let cache = st.cache.clone();
    tauri::async_runtime::spawn(async move { cache.preresolve(&id).await });
    Ok(())
}

/// Starts background caching of upcoming tracks (prefetch).
#[tauri::command]
pub fn prefetch(st: S<'_>, item: Item) -> R<()> {
    let Some(id) = item.video_id.clone() else { return Ok(()) };
    if crate::library::is_local(&id) {
        return Ok(());
    }
    st.cache.upsert_meta(&item);
    if st.cache.cached(&id).is_none() {
        st.cache.ensure_transfer(&id);
    }
    Ok(())
}

#[tauri::command]
pub fn cache_stats(st: S<'_>) -> CacheStats {
    st.cache.stats()
}

#[tauri::command]
pub fn cached_tracks(st: S<'_>) -> Vec<Item> {
    st.cache.cached_items()
}

#[tauri::command]
pub fn cached_ids(st: S<'_>, ids: Vec<String>) -> Vec<String> {
    st.cache.cached_ids(&ids)
}

#[tauri::command]
pub fn clear_cache(st: S<'_>) -> CacheStats {
    st.cache.clear();
    st.cache.stats()
}

#[tauri::command]
pub fn save_settings(st: S<'_>, settings: Settings) -> Settings {
    let mut s = st.settings.write();
    let keep_version = s.version;
    *s = settings;
    s.version = keep_version;
    if s.active_profile().is_none() {
        if let Some(p) = s.proxies.first() {
            s.active_proxy = p.id.clone();
        }
    }
    s.save();
    crate::ai::mcp::write_discovery(st.port, &st.token, s.ai.mcp);
    s.clone()
}

#[tauri::command]
pub async fn proxy_detect(st: S<'_>) -> R<Settings> {
    let found = net::detect_local().await;
    let mut s = st.settings.write();
    net::merge_profiles(&mut s, found);
    s.save();
    Ok(s.clone())
}

#[tauri::command]
pub async fn proxy_test(profile: ProxyProfile) -> R<ProxyTest> {
    Ok(net::test_profile(&profile).await)
}

#[tauri::command]
pub async fn auth_device_start(st: S<'_>, client_id: String, client_secret: String) -> R<DeviceCode> {
    {
        let mut s = st.settings.write();
        s.oauth_client_id = client_id.trim().to_string();
        s.save();
    }
    if !client_secret.trim().is_empty() {
        st.auth.set_client_secret(client_secret.trim()).map_err(e)?;
    }
    let code = st.auth.start_device_flow().await.map_err(e)?;
    if let Ok(mut cb) = arboard::Clipboard::new() {
        let _ = cb.set_text(code.user_code.clone());
    }
    if let Err(err) = open::that_detached(&code.verification_url) {
        tracing::warn!("could not open browser: {err}");
    }
    Ok(code)
}

#[tauri::command]
pub fn auth_cancel(st: S<'_>) {
    st.auth.cancel_device_flow();
}

#[tauri::command]
pub fn auth_status(st: S<'_>) -> AuthStatus {
    st.auth.status()
}

#[tauri::command]
pub fn auth_sign_out(st: S<'_>) {
    st.auth.sign_out();
}

/// Opens the Google/YouTube login page in the default Windows browser.
#[tauri::command]
pub async fn signin_browser_start(st: S<'_>) -> R<crate::browser_signin::DefaultBrowser> {
    let saved = st.settings.read().signin_browser.clone();
    crate::browser_signin::open_login(&saved).map_err(e)
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserChoice {
    browsers: Vec<crate::browser_signin::BrowserInfo>,
    selected: Option<String>,
    profile: Option<String>,
}

/// Installed browsers for the "Sign-in browser" picker, plus the one Nava will use.
#[tauri::command]
pub async fn signin_browsers(st: S<'_>) -> R<BrowserChoice> {
    let saved = st.settings.read().signin_browser.clone();
    tokio::task::spawn_blocking(move || {
        let sel = crate::browser_signin::pick_browser(&saved);
        BrowserChoice {
            browsers: crate::browser_signin::installed_browsers(),
            profile: sel.as_ref().and_then(|b| crate::browser_signin::active_profile(&b.id)),
            selected: sel.map(|b| b.id),
        }
    })
    .await
    .map_err(|x| x.to_string())
}

/// After the user signed in in the browser: import its youtube.com session, store it (DPAPI)
/// and confirm with an authenticated InnerTube call. Returns the account name.
#[tauri::command]
pub async fn signin_browser_import(st: S<'_>) -> R<String> {
    let saved = st.settings.read().signin_browser.clone();
    let header = crate::browser_signin::import_cookies(&saved, st.net.proxy_url()).await.map_err(e)?;
    st.auth.set_cookies(header).map_err(e)?;
    match st.yt.account_name().await {
        Ok(Some(n)) => {
            tracing::info!("browser sign-in verified (account name received)");
            Ok(n)
        }
        Ok(None) => Ok("your account".into()),
        Err(err) => {
            tracing::warn!("account check after browser sign-in failed: {err}");
            Ok("your account".into())
        }
    }
}

#[tauri::command]
pub async fn account_name(st: S<'_>) -> R<Option<String>> {
    if !st.auth.status().signed_in {
        return Ok(None);
    }
    st.yt.account_name().await.map_err(e)
}

#[tauri::command]
pub async fn open_signin_window(app: AppHandle) -> R<()> {
    webwin::open_signin(&app).map_err(e)
}

#[tauri::command]
pub async fn capture_signin(app: AppHandle) -> R<()> {
    match webwin::capture_cookies(&app, "signin").await {
        Ok(()) => Ok(()),
        Err(_) => webwin::capture_cookies(&app, "webmode").await.map_err(e),
    }
}

#[tauri::command]
pub async fn open_web_mode(app: AppHandle) -> R<()> {
    webwin::open_webmode(&app).map_err(e)
}

/// Local likes first, then YouTube liked songs (when signed in), de-duplicated.
#[tauri::command]
pub async fn liked_songs(st: S<'_>) -> R<Collection> {
    let mut tracks = st.cache.liked_items();
    let mut c = Collection { title: "Liked songs".into(), ..Default::default() };
    if st.auth.status().signed_in {
        match st.yt.liked_songs().await {
            Ok(yt) => {
                for t in yt.tracks {
                    if t.video_id.is_some() && !tracks.iter().any(|x| x.video_id == t.video_id) {
                        tracks.push(t);
                    }
                }
                c.thumbnail = yt.thumbnail;
            }
            Err(err) => tracing::warn!("YouTube liked songs failed (showing local likes): {err}"),
        }
    }
    if c.thumbnail.is_none() {
        c.thumbnail = tracks.iter().find_map(|t| t.thumbnail.clone());
    }
    c.tracks = tracks;
    mark_cached(&st, &mut c.tracks);
    Ok(c)
}

#[tauri::command]
pub fn liked_ids(st: S<'_>) -> Vec<String> {
    st.cache.liked_ids()
}

/// Toggles a favorite: local SQLite always, YouTube like/removelike when signed in,
/// and (when liking) the auto MP3 export to <download dir>\Liked.
#[tauri::command]
pub async fn like_track(st: S<'_>, item: Item, like: bool) -> R<()> {
    let Some(vid) = item.video_id.clone() else { return Err("This item cannot be liked.".into()) };
    st.cache.set_like(&item, like);
    if like {
        st.library.remember(&item, true);
    }
    if crate::library::is_local(&vid) {
        return Ok(()); // local files: liked locally only (already on disk, never sent to YouTube)
    }
    st.cache.upsert_meta(&item);
    if like {
        st.library.set_blocked(&item, false); // liking a disliked song lifts the block
    }
    if like && st.settings.read().auto_save_liked {
        st.downloads.enqueue_to(vec![item.clone()], "mp3", Some("Liked"), true);
    }
    if st.auth.status().signed_in {
        if let Err(err) = st.yt.rate(&vid, like).await {
            tracing::warn!("YouTube like sync failed for {vid}: {err}");
        }
    }
    Ok(())
}

/// Exports every liked song as MP3 into <download dir>\Liked, skipping files that exist.
#[tauri::command]
pub async fn sync_liked_mp3(st: S<'_>) -> R<usize> {
    let c = liked_songs(st.clone()).await?; // already without disliked songs
    Ok(st.downloads.enqueue_to(c.tracks, "mp3", Some("Liked"), true))
}

#[tauri::command]
pub async fn library_playlists(st: S<'_>) -> R<Vec<Item>> {
    if !st.auth.status().signed_in {
        return Ok(vec![]);
    }
    st.yt.library_playlists().await.map_err(e)
}

#[tauri::command]
pub async fn rate_track(st: S<'_>, video_id: String, like: bool) -> R<()> {
    if !st.auth.status().signed_in {
        return Err("Sign in to like songs on YouTube Music.".into());
    }
    st.yt.rate(&video_id, like).await.map_err(e)
}

#[tauri::command]
pub fn download_tracks(st: S<'_>, tracks: Vec<Item>, format: Option<String>) -> usize {
    let fmt = format.unwrap_or_else(|| st.settings.read().download_format.clone());
    let blocked = st.library.blocked_set();
    let tracks: Vec<Item> = tracks
        .into_iter()
        .filter(|t| !t.video_id.as_deref().is_some_and(|v| crate::library::is_local(v) || blocked.contains(v)))
        .collect();
    st.downloads.enqueue(tracks, &fmt)
}

#[tauri::command]
pub fn downloads_list(st: S<'_>) -> Vec<DownloadItem> {
    st.downloads.list()
}

#[tauri::command]
pub fn downloads_clear(st: S<'_>) -> Vec<DownloadItem> {
    st.downloads.clear_finished();
    st.downloads.list()
}

#[tauri::command]
pub fn open_path(st: S<'_>, path: Option<String>) -> R<()> {
    let p = path.unwrap_or_else(|| st.settings.read().download_dir.clone());
    let _ = std::fs::create_dir_all(&p);
    open::that_detached(p).map_err(e)
}

/// Opens an https link in the default browser (help links in Settings).
#[tauri::command]
pub fn open_url(url: String) -> R<()> {
    if !url.starts_with("https://") {
        return Err("only https links".into());
    }
    open::that_detached(url).map_err(e)
}

#[tauri::command]
pub async fn media_update(app: AppHandle, st: S<'_>, title: String, artist: String, album: String, thumbnail: Option<String>, duration: Option<f64>) -> R<()> {
    let cover_path = match thumbnail {
        Some(u) if u.starts_with(crate::library::ART_PREFIX) => {
            let hex = u[crate::library::ART_PREFIX.len()..].to_string();
            let lib = st.library.clone();
            tokio::task::spawn_blocking(move || {
                let (b, _) = lib.art(&hex)?;
                let p = crate::paths::image_cache_dir().join(format!("local-{hex}"));
                std::fs::write(&p, b).ok()?;
                Some(p.to_string_lossy().into_owned())
            })
            .await
            .ok()
            .flatten()
        }
        Some(u) if u.starts_with(crate::subsonic::ART_PREFIX) => match crate::subsonic::split(&u).and_then(|(sid, c)| crate::subsonic::find(&st, sid).map(|cfg| (cfg, c.to_string()))) {
            Some((cfg, c)) => crate::subsonic::cover_file(&cfg, &c).await.ok().map(|p| p.to_string_lossy().into_owned()),
            None => None,
        },
        Some(u) => crate::server::fetch_image(&st, &u).await.ok().map(|p| p.to_string_lossy().into_owned()),
        None => None,
    };
    // No cover (or it failed to load): show the Nava logo in the Windows media overlay.
    let cover_path = cover_path.or_else(|| {
        let p = crate::paths::image_cache_dir().join("nava-logo.png");
        (p.is_file() || std::fs::write(&p, include_bytes!("../icons/128x128@2x.png")).is_ok()).then(|| p.to_string_lossy().into_owned())
    });
    media::set_metadata(&app, NowPlaying { title, artist, album, cover_path, duration });
    Ok(())
}

#[tauri::command]
pub fn media_state(app: AppHandle, playing: bool, position: f64) {
    media::set_playback(&app, playing, position);
}

#[tauri::command]
pub fn log_frontend(level: String, message: String) {
    match level.as_str() {
        "error" => tracing::error!("[ui] {message}"),
        "warn" => tracing::warn!("[ui] {message}"),
        _ => tracing::info!("[ui] {message}"),
    }
}

// ---------------------------------------------------------------- local library + playlists

#[tauri::command]
pub async fn local_scan(st: S<'_>) -> R<crate::library::ScanResult> {
    let folders = scan_folders(&st.settings.read());
    let lib = st.library.clone();
    tokio::task::spawn_blocking(move || lib.scan(&folders)).await.map_err(|x| x.to_string())
}

#[tauri::command]
pub fn local_tracks(st: S<'_>, query: Option<String>) -> Vec<Item> {
    st.library.tracks(query.as_deref(), 5000)
}

#[tauri::command]
pub fn local_count(st: S<'_>) -> usize {
    st.library.count()
}

#[tauri::command]
pub fn playlists_list(st: S<'_>) -> Vec<crate::library::PlaylistInfo> {
    let mut v = st.library.playlists();
    if v.iter().any(|p| p.smart.is_some()) {
        let (cached, liked) = (st.cache.cached_items(), st.cache.liked_items());
        for p in v.iter_mut() {
            if let Some(rule) = p.smart.clone() {
                let items = st.library.smart_items(&rule, &cached, &liked);
                p.count = items.len();
                p.thumbnail = items.iter().find_map(|i| i.thumbnail.clone());
                p.covers = crate::library::covers_of(&items);
            }
        }
    }
    v
}

#[tauri::command]
pub fn playlist_create(st: S<'_>, name: String, yt_id: Option<String>, items: Option<Vec<Item>>) -> R<crate::library::PlaylistInfo> {
    st.library.create(&name, yt_id, items.unwrap_or_default()).map_err(e)
}

#[tauri::command]
pub fn playlist_rename(st: S<'_>, id: String, name: String) -> R<()> {
    st.library.rename(&id, &name).map_err(e)
}

#[tauri::command]
pub fn playlist_delete(st: S<'_>, id: String) -> R<()> {
    st.library.delete(&id).map_err(e)
}

#[tauri::command]
pub fn playlist_get(st: S<'_>, id: String) -> R<Collection> {
    let mut c = match st.library.smart_rule(&id) {
        Some(rule) => st.library.smart_collection(&id, &rule, &st.cache.cached_items(), &st.cache.liked_items()).map_err(e)?,
        None => st.library.get(&id).map_err(e)?,
    };
    let ids: Vec<String> = c.tracks.iter().filter(|t| t.kind != "local").filter_map(|t| t.video_id.clone()).collect();
    let cached = st.cache.cached_ids(&ids);
    for t in c.tracks.iter_mut().filter(|t| t.kind != "local") {
        t.cached = t.video_id.as_ref().is_some_and(|v| cached.contains(v));
    }
    Ok(c)
}

#[tauri::command]
pub fn playlist_add(st: S<'_>, id: String, items: Vec<Item>) -> R<usize> {
    st.library.add(&id, items).map_err(e)
}

#[tauri::command]
pub fn playlist_remove(st: S<'_>, id: String, index: usize) -> R<()> {
    st.library.remove(&id, index).map_err(e)
}

#[tauri::command]
pub fn playlist_move(st: S<'_>, id: String, from: usize, to: usize) -> R<()> {
    st.library.move_item(&id, from, to).map_err(e)
}
/// Local folders plus the download folder (so "Downloaded" and Liked MP3s are indexed).
pub fn scan_folders(s: &Settings) -> Vec<String> {
    let mut v = s.local_folders.clone();
    let dl = s.download_dir.to_lowercase();
    if !dl.is_empty() && !v.iter().any(|f| dl.starts_with(&f.to_lowercase())) {
        v.push(s.download_dir.clone());
    }
    v
}

// ---------------------------------------------------------------- history, favorites, cleanup

#[tauri::command]
pub fn history_record(st: S<'_>, item: Item, started: i64, played_ms: i64, completed: bool) {
    st.library.record_play(&item, started, played_ms, completed);
}

#[tauri::command]
pub fn last_listened(st: S<'_>) -> Vec<crate::history::HistoryEntry> {
    let mut v = st.library.last_listened(300);
    let blocked = st.library.blocked_set();
    v.retain(|h| !h.item.video_id.as_ref().is_some_and(|x| blocked.contains(x)));
    let ids: Vec<String> = v.iter().filter_map(|h| h.item.video_id.clone()).collect();
    let cached = st.cache.cached_ids(&ids);
    for h in v.iter_mut().filter(|h| h.item.kind != "local") {
        h.item.cached = h.item.video_id.as_ref().is_some_and(|x| cached.contains(x));
    }
    v
}

#[tauri::command]
pub fn favorites_list(st: S<'_>) -> Collection {
    let mut tracks = st.library.favorites();
    mark_cached(&st, &mut tracks);
    Collection {
        id: "favorites".into(),
        kind: "favorites".into(),
        title: "Favorites".into(),
        subtitle: format!("{} tracks", tracks.len()),
        second_subtitle: "Starred in Nava - kept on this PC, separate from YouTube likes".into(),
        thumbnail: tracks.iter().find_map(|t| t.thumbnail.clone()),
        tracks,
        ..Default::default()
    }
}

#[tauri::command]
pub fn favorite_ids(st: S<'_>) -> Vec<String> {
    st.library.favorite_ids()
}

#[tauri::command]
pub fn favorite_set(st: S<'_>, item: Item, on: bool) {
    st.library.set_favorite(&item, on);
}

// ---------------------------------------------------------------- dislike (block)

#[tauri::command]
pub fn blocked_ids(st: S<'_>) -> Vec<String> {
    st.library.blocked_ids()
}

#[tauri::command]
pub fn blocked_list(st: S<'_>) -> Vec<Item> {
    st.library.blocked()
}

/// Dislike: hidden everywhere in Nava, never queued or downloaded, unstarred and unliked;
/// also a YouTube Music dislike when signed in (better recommendations).
#[tauri::command]
pub async fn block_set(st: S<'_>, item: Item, on: bool) -> R<()> {
    let Some(vid) = item.video_id.clone() else { return Err("This item cannot be disliked.".into()) };
    st.library.set_blocked(&item, on);
    if crate::library::is_local(&vid) || vid.starts_with("radio:") {
        return Ok(());
    }
    let was_liked = st.cache.liked_ids().contains(&vid);
    if on && was_liked {
        st.cache.set_like(&item, false);
    }
    if st.auth.status().signed_in {
        if let Err(err) = st.yt.dislike(&vid, on).await {
            tracing::warn!("YouTube dislike sync failed for {vid}: {err}");
        }
    }
    Ok(())
}

#[tauri::command]
pub fn keep_ids(st: S<'_>) -> Vec<String> {
    st.library.keep_ids()
}

#[tauri::command]
pub fn keep_set(st: S<'_>, item: Item, on: bool) {
    st.library.set_keep(&item, on);
}

#[tauri::command]
pub fn downloaded_tracks(st: S<'_>) -> Vec<Item> {
    let dir = st.settings.read().download_dir.clone();
    st.library.tracks_under(&dir)
}

/// Opens Explorer with the track's file selected (local file or downloaded copy).
#[tauri::command]
pub fn reveal_track(st: S<'_>, item: Item) -> R<()> {
    let vid = item.video_id.clone().unwrap_or_default();
    let path = if let Some(hex) = vid.strip_prefix(crate::library::PREFIX) {
        st.library.path(hex)
    } else {
        st.downloads
            .list()
            .into_iter()
            .rev()
            .find(|d| d.video_id == vid && d.path.is_some())
            .and_then(|d| d.path.map(std::path::PathBuf::from))
            .filter(|p| p.exists())
            .or_else(|| st.library.find_file(&item.title, item.artists.first().map(|a| a.name.as_str()).unwrap_or("")))
    };
    let Some(p) = path.filter(|p| p.exists()) else { return Err("No file on this PC for this song yet. Download it first.".into()) };
    let mut cmd = std::process::Command::new("explorer.exe");
    cmd.arg(format!("/select,{}", p.display()));
    cmd.spawn().map(|_| ()).map_err(e)
}

/// Smart cleanup. `force` runs now; otherwise at most once a day.
pub async fn run_cleanup(st: &Arc<AppState>, force: bool) -> usize {
    let rules = st.settings.read().cleanup;
    if !rules.enabled {
        return 0;
    }
    let today = (crate::auth::now() / 86_400).to_string();
    if !force && st.library.meta_get("cleanup_day").as_deref() == Some(today.as_str()) {
        return 0;
    }
    st.library.meta_set("cleanup_day", &today);
    let liked = st.cache.liked_with_time();
    let (n, unlike) = st.library.run_cleanup(&rules, &liked);
    let signed_in = st.auth.status().signed_in;
    for it in unlike {
        st.cache.set_like(&it, false);
        if signed_in && !it.video_id.as_deref().is_some_and(crate::library::is_local) {
            if let Some(v) = it.video_id.as_deref() {
                if let Err(err) = st.yt.rate(v, false).await {
                    tracing::warn!("cleanup un-like on YouTube failed: {err}");
                }
            }
        }
    }
    tracing::info!("smart cleanup removed {n} songs");
    n
}

#[tauri::command]
pub async fn cleanup_run(st: S<'_>) -> R<usize> {
    Ok(run_cleanup(&st, true).await)
}

#[tauri::command]
pub fn cleanup_removed(st: S<'_>) -> Vec<crate::history::RemovedEntry> {
    st.library.removed()
}

#[tauri::command]
pub async fn cleanup_restore(st: S<'_>, id: i64) -> R<()> {
    let ent = st.library.restore(id).map_err(e)?;
    if ent.source == "liked" {
        st.cache.set_like(&ent.item, true);
        if st.auth.status().signed_in && !ent.item.video_id.as_deref().is_some_and(crate::library::is_local) {
            if let Some(v) = ent.item.video_id.as_deref() {
                st.yt.rate(v, true).await.map_err(e)?;
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- personal music servers (Subsonic / Navidrome)

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerInfo {
    #[serde(flatten)]
    pub cfg: crate::subsonic::ServerCfg,
    pub has_password: bool,
}

fn server_cfg(st: &AppState, id: &str) -> R<crate::subsonic::ServerCfg> {
    crate::subsonic::find(st, id).ok_or_else(|| "Server not found (Settings > Servers)".to_string())
}

#[tauri::command]
pub fn server_list(st: S<'_>) -> Vec<ServerInfo> {
    st.settings.read().servers.iter().map(|c| ServerInfo { has_password: crate::subsonic::has_password(&c.id), cfg: c.clone() }).collect()
}

/// Tests a connection. `password` empty = use the saved one.
#[tauri::command]
pub async fn server_test(st: S<'_>, cfg: crate::subsonic::ServerCfg, password: String) -> R<String> {
    let pw = if password.is_empty() { crate::auth::kr_get(&format!("subsonic:{}", cfg.id)).unwrap_or_default() } else { password };
    if pw.is_empty() {
        return Err("Enter the password".into());
    }
    let _ = &st;
    crate::subsonic::ping_with(&cfg, &pw).await.map_err(e)
}

/// Adds or updates a server; a non-empty password is (re)saved in Credential Manager.
#[tauri::command]
pub async fn server_save(st: S<'_>, mut cfg: crate::subsonic::ServerCfg, password: String) -> R<Vec<ServerInfo>> {
    if cfg.url.trim().is_empty() || cfg.username.trim().is_empty() {
        return Err("URL and user name are required".into());
    }
    cfg.url = crate::subsonic::base(&cfg.url);
    cfg.username = cfg.username.trim().to_string();
    if !crate::subsonic::safe_id(&cfg.id) {
        cfg.id = format!("s{}", crate::auth::now() % 1_000_000_000);
    }
    if cfg.name.trim().is_empty() {
        cfg.name = url::Url::parse(&cfg.url).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_else(|| "Server".into());
    }
    if !password.is_empty() {
        crate::subsonic::ping_with(&cfg, &password).await.map_err(e)?;
        crate::subsonic::set_password(&cfg.id, &password).map_err(e)?;
    } else if !crate::subsonic::has_password(&cfg.id) {
        return Err("Enter the password".into());
    }
    {
        let mut s = st.settings.write();
        match s.servers.iter_mut().find(|c| c.id == cfg.id) {
            Some(c) => *c = cfg,
            None => s.servers.push(cfg),
        }
        s.save();
    }
    Ok(server_list(st))
}

#[tauri::command]
pub fn server_remove(st: S<'_>, id: String) -> R<Vec<ServerInfo>> {
    {
        let mut s = st.settings.write();
        s.servers.retain(|c| c.id != id);
        s.save();
    }
    crate::subsonic::delete_password(&id);
    Ok(server_list(st))
}

#[tauri::command]
pub async fn server_artists(st: S<'_>, id: String) -> R<Vec<Item>> {
    crate::subsonic::artists(&server_cfg(&st, &id)?).await.map_err(e)
}

#[tauri::command]
pub async fn server_albums(st: S<'_>, id: String, kind: String, offset: u32) -> R<Vec<Item>> {
    crate::subsonic::albums(&server_cfg(&st, &id)?, &kind, offset).await.map_err(e)
}

#[tauri::command]
pub async fn server_playlists(st: S<'_>, id: String) -> R<Vec<Item>> {
    crate::subsonic::playlists(&server_cfg(&st, &id)?).await.map_err(e)
}

#[tauri::command]
pub async fn server_search(st: S<'_>, id: String, query: String) -> R<crate::subsonic::SearchResult> {
    crate::subsonic::search(&server_cfg(&st, &id)?, &query).await.map_err(e)
}

#[derive(Serialize)]
pub struct ServerPage {
    pub collection: Collection,
    pub albums: Vec<Item>,
}

/// Opens a server browse id: "srv:<server>:album|artist|playlist:<id>".
#[tauri::command]
pub async fn server_open(st: S<'_>, browse_id: String) -> R<ServerPage> {
    let (sid, rest) = crate::subsonic::split(&browse_id).ok_or("bad server id")?;
    let cfg = server_cfg(&st, sid)?;
    let (kind, id) = rest.split_once(':').ok_or("bad server id")?;
    match kind {
        "album" => Ok(ServerPage { collection: crate::subsonic::album(&cfg, id).await.map_err(e)?, albums: vec![] }),
        "playlist" => Ok(ServerPage { collection: crate::subsonic::playlist(&cfg, id).await.map_err(e)?, albums: vec![] }),
        "artist" => {
            let (collection, albums) = crate::subsonic::artist(&cfg, id).await.map_err(e)?;
            Ok(ServerPage { collection, albums })
        }
        _ => Err("unknown server page".into()),
    }
}

/// Reports "now playing" (submission=false) or a finished play (submission=true) back to the server.
#[tauri::command]
pub async fn server_scrobble(st: S<'_>, video_id: String, submission: bool) -> R<()> {
    let Some((sid, song)) = crate::subsonic::split(&video_id) else { return Ok(()) };
    let cfg = server_cfg(&st, sid)?;
    if !cfg.scrobble {
        return Ok(());
    }
    crate::subsonic::scrobble(&cfg, song, submission).await.map_err(e)
}

// ---- Sponsor slots + playlist import ----

#[tauri::command]
pub fn sponsors_config() -> crate::sponsors::SponsorConfig {
    crate::sponsors::cached()
}

/// kind = "json" (Nava Spicetify export) | "csv" (Exportify). `name` = file name (used for CSV titles).
#[tauri::command]
pub fn import_parse(kind: String, text: String, name: Option<String>) -> R<crate::import::SrcList> {
    match kind.as_str() {
        "json" => crate::import::list_from_json(&text),
        _ => {
            let n = name.unwrap_or_default();
            let n = n.trim_end_matches(".csv").replace('_', " ").trim().to_string();
            crate::import::tracks_from_csv(&text).map(|tracks| crate::import::SrcList { name: if n.is_empty() { "Imported playlist".into() } else { n }, tracks })
        }
    }
}

/// Public Spotify playlist link -> tracks via the public embed page (no login, no API key).
#[tauri::command]
pub async fn import_spotify_url(st: S<'_>, url: String) -> R<crate::import::SrcList> {
    let id = crate::import::playlist_id(&url).ok_or("That is not a Spotify playlist link.")?;
    let page = format!("https://open.spotify.com/embed/playlist/{id}");
    let resp = st.net.client().get(&page).timeout(std::time::Duration::from_secs(20)).send().await
        .map_err(|_| "Could not reach Spotify. Try the CSV file (Exportify) or the Spicetify extension instead.".to_string())?;
    if !resp.status().is_success() {
        return Err(format!("Spotify answered {} for this playlist (private?). Try the CSV file or the Spicetify extension instead.", resp.status().as_u16()));
    }
    let html = resp.text().await.map_err(e)?;
    crate::import::list_from_embed(&html).map_err(|m| format!("{m} Try the CSV file (Exportify) or the Spicetify extension instead."))
}

#[tauri::command]
pub async fn import_match(app: AppHandle, st: S<'_>, tracks: Vec<crate::import::SrcTrack>) -> R<Vec<crate::import::MatchResult>> {
    Ok(crate::import::run_match(app, st.inner().clone(), tracks).await)
}

#[tauri::command]
pub fn import_cancel() {
    crate::import::cancel();
}

// ------------------------------------------------------------ MIX

/// One MIX batch. phase "fast": local sources only (Downloads, Favourites, Last listened, local likes), so the
/// first track starts at once. phase "more": YouTube likes (signed in) + random songs from each Subsonic server
/// (an unreachable server is skipped). `seen` = video ids already queued, so batches never repeat a track.
#[tauri::command]
pub async fn mix_build(st: S<'_>, phase: String, seen: Vec<String>) -> R<Vec<Item>> {
    let src = st.settings.read().mix.clone();
    let fast = phase != "more";
    let downloads = if src.downloads && fast {
        let dir = st.settings.read().download_dir.clone();
        st.library.tracks_under(&dir)
    } else {
        vec![]
    };
    let mut lists: Vec<Vec<Item>> = vec![];
    if fast {
        lists.push(downloads.clone());
        lists.push(if src.favorites { st.library.favorites() } else { vec![] });
        lists.push(if src.liked { st.cache.liked_items() } else { vec![] });
        lists.push(if src.history { st.library.last_listened(400).into_iter().map(|h| h.item).collect() } else { vec![] });
    } else {
        if src.liked && st.auth.status().signed_in {
            match tokio::time::timeout(std::time::Duration::from_secs(12), st.yt.liked_songs()).await {
                Ok(Ok(c)) => lists.push(c.tracks),
                Ok(Err(err)) => tracing::warn!("MIX: YouTube likes failed: {err}"),
                Err(_) => tracing::warn!("MIX: YouTube likes timed out"),
            }
        }
        if src.server {
            let servers = st.settings.read().servers.clone();
            let jobs = servers.into_iter().filter(|c| crate::subsonic::has_password(&c.id)).map(|c| async move {
                match crate::subsonic::random_songs(&c, 120).await {
                    Ok(v) => v,
                    Err(err) => {
                        tracing::warn!("MIX: skipping server {}: {err}", c.name);
                        vec![]
                    }
                }
            });
            lists.extend(futures_util::future::join_all(jobs).await);
        }
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let stats = st.library.all_stats();
    let liked: std::collections::HashSet<String> = st.cache.liked_items().into_iter().filter_map(|i| i.video_id).collect();
    let favs: std::collections::HashSet<String> = st.library.favorite_ids().into_iter().collect();
    let bad: std::collections::HashSet<String> = st.cache.unavailable_ids().into_iter().collect();
    let sources: Vec<Vec<crate::mix::Cand>> = lists
        .into_iter()
        .map(|l| {
            l.into_iter()
                .filter(|i| i.video_id.as_ref().is_some_and(|v| !bad.contains(v) && !v.starts_with("radio:")))
                .map(|item| {
                    let id = item.video_id.clone().unwrap_or_default();
                    let sig = crate::prefs::Signals {
                        stats: stats.get(&id).copied().unwrap_or_default(),
                        liked: liked.contains(&id),
                        favorite: favs.contains(&id),
                        downloaded: id.starts_with(crate::library::PREFIX),
                    };
                    crate::mix::Cand { score: crate::prefs::score(now, &sig), item }
                })
                .collect()
        })
        .collect();
    let mut seen: std::collections::HashSet<String> = seen.into_iter().collect();
    let mut out = crate::mix::weave(&mut rand::thread_rng(), sources, &mut seen, 150);
    mark_cached(&st, &mut out);
    Ok(out)
}
