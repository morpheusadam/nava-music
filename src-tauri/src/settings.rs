//! Persistent user settings (`%APPDATA%\Nava\settings.json`). No secrets live here.
use serde::{Deserialize, Serialize};

use crate::paths;

pub const SETTINGS_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ProxyKind {
    Http,
    Socks5,
    Direct,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyProfile {
    pub id: String,
    pub name: String,
    pub kind: ProxyKind,
    #[serde(default)]
    pub host: String,
    #[serde(default)]
    pub port: u16,
}

impl ProxyProfile {
    /// URL usable by reqwest / yt-dlp / Chromium `--proxy-server`. `None` for direct.
    pub fn url(&self) -> Option<String> {
        match self.kind {
            ProxyKind::Direct => None,
            ProxyKind::Http => Some(format!("http://{}:{}", self.host, self.port)),
            ProxyKind::Socks5 => Some(format!("socks5://{}:{}", self.host, self.port)),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub version: u32,
    pub proxies: Vec<ProxyProfile>,
    pub active_proxy: String,
    pub auto_failover: bool,
    /// "saver" | "normal" | "high"
    pub quality: String,
    pub cache_limit_mb: u64,
    pub download_dir: String,
    /// "opus" | "mp3"
    pub download_format: String,
    pub close_to_tray: bool,
    pub accent: String,
    pub language: String,
    pub oauth_client_id: String,
    pub volume: f64,
    /// Liked songs are exported as MP3 to <download dir>\Liked.
    pub auto_save_liked: bool,
    /// Show a Persian translation line under each lyric line.
    pub translate_lyrics: bool,
    /// Folders scanned for local audio files.
    pub local_folders: Vec<String>,
    /// Browser id for "Sign in with Google" (empty = Chrome if installed, else the Windows default).
    pub signin_browser: String,
    /// Smart cleanup of Favorites / Liked / playlists.
    pub cleanup: crate::history::CleanupRules,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            proxies: vec![],
            active_proxy: String::new(),
            auto_failover: true,
            quality: "normal".into(),
            cache_limit_mb: 5 * 1024,
            download_dir: paths::default_download_dir().to_string_lossy().into_owned(),
            download_format: "opus".into(),
            close_to_tray: true,
            accent: "pomegranate".into(),
            language: "en".into(),
            oauth_client_id: String::new(),
            volume: 0.8,
            auto_save_liked: true,
            translate_lyrics: true,
            signin_browser: String::new(),
            cleanup: Default::default(),
            local_folders: dirs::audio_dir().map(|p| vec![p.to_string_lossy().into_owned()]).unwrap_or_default(),
        }
    }
}

impl Settings {
    pub fn load() -> Self {
        let path = paths::settings_path();
        match std::fs::read_to_string(&path) {
            Ok(s) => match serde_json::from_str::<Settings>(&s) {
                Ok(mut st) => {
                    st.version = SETTINGS_VERSION;
                    st
                }
                Err(e) => {
                    tracing::warn!("settings.json is invalid ({e}); using defaults");
                    Settings::default()
                }
            },
            Err(_) => Settings::default(),
        }
    }

    pub fn save(&self) {
        let path = paths::settings_path();
        match serde_json::to_string_pretty(self) {
            Ok(s) => {
                let tmp = path.with_extension("json.tmp");
                if std::fs::write(&tmp, s).is_ok() {
                    let _ = std::fs::rename(&tmp, &path);
                }
            }
            Err(e) => tracing::error!("could not serialize settings: {e}"),
        }
    }

    pub fn active_profile(&self) -> Option<&ProxyProfile> {
        self.proxies.iter().find(|p| p.id == self.active_proxy)
    }
}
