//! Persistent user settings (`%APPDATA%\Nava\settings.json`). No secrets live here.
use serde::{Deserialize, Serialize};

use crate::paths;

pub const SETTINGS_VERSION: u32 = 4;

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
    /// Also use the Gemini keys saved by Dualyrics (decrypted at runtime, never copied).
    pub lyrics_use_dualyrics: bool,
    /// Folders scanned for local audio files.
    pub local_folders: Vec<String>,
    /// Browser id for "Sign in with Google" (empty = Chrome if installed, else the Windows default).
    pub signin_browser: String,
    /// Smart cleanup of Favorites / Liked / playlists.
    pub cleanup: crate::history::CleanupRules,
    /// Audio visualizer strip above the player bar.
    pub visualizer: Visualizer,
    /// Little pixel pet walking on top of the player bar.
    pub pet: Pet,
    /// CPU/RAM options.
    pub performance: Performance,
    /// Sources mixed by the MIX page.
    pub mix: MixSources,
    /// Show sponsor cards when the remote sponsors.json enables them (see docs/SPONSORS.md).
    pub show_sponsors: bool,
    /// Personal music servers (Subsonic API: Navidrome...). Passwords live only in Credential Manager.
    pub servers: Vec<crate::subsonic::ServerCfg>,
    /// Extra Sound (boost / EQ / loudness) and live FX; applied in the WebView with native Web Audio nodes.
    pub sound: Sound,
    /// AI assistant + MCP server.
    pub ai: AiSettings,
    /// Backup: which parts are exported/imported and where backups go.
    pub backup: BackupSettings,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AiSettings {
    /// "gemini" (only one implemented now; see ai/mod.rs PROVIDERS).
    pub provider: String,
    /// Preferred model ("" = automatic fallback list).
    pub model: String,
    /// Serve the music tools to outside AI apps over MCP (loopback only, token protected).
    pub mcp: bool,
}

impl Default for AiSettings {
    fn default() -> Self {
        Self { provider: "gemini".into(), model: String::new(), mcp: true }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BackupSettings {
    /// Parts included by default: settings, favorites, playlists, history, liked, disliked, radio, files.
    pub parts: Vec<String>,
    /// Folder for new backups ("" = "Nava Backups" in Documents).
    pub dir: String,
}

impl Default for BackupSettings {
    fn default() -> Self {
        Self { parts: ["settings", "favorites", "playlists", "history", "liked", "disliked", "radio"].iter().map(|s| s.to_string()).collect(), dir: String::new() }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SoundPreset {
    pub name: String,
    /// Map of effect id -> { on, ...params } (shape owned by src/lib/audiofx.ts).
    pub fx: serde_json::Value,
}

impl Default for SoundPreset {
    fn default() -> Self {
        Self { name: String::new(), fx: serde_json::Value::Object(Default::default()) }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Sound {
    /// Extra Sound master switch (boost, EQ, loudness).
    pub extra: bool,
    /// Volume boost beyond 100%: 1.0 ..= 3.0.
    pub boost: f64,
    /// Loudness normalization (auto gain).
    pub normalize: bool,
    /// Bass boost in dB (0..12) and clarity in dB (0..10).
    pub bass: f64,
    pub clarity: f64,
    /// 10 band EQ gains in dB (31 Hz .. 16 kHz).
    pub eq: Vec<f64>,
    pub eq_preset: String,
    /// Stereo width 0..2 (1 = unchanged).
    pub width: f64,
    pub night: bool,
    /// FX master switch + per-effect settings.
    pub fx_on: bool,
    pub fx: serde_json::Value,
    pub fx_preset: String,
    pub presets: Vec<SoundPreset>,
    /// Remember EQ / FX per track.
    pub per_track: bool,
}

impl Default for Sound {
    fn default() -> Self {
        Self {
            extra: false,
            boost: 1.0,
            normalize: true,
            bass: 0.0,
            clarity: 0.0,
            eq: vec![0.0; 10],
            eq_preset: "Flat".into(),
            width: 1.0,
            night: false,
            fx_on: false,
            fx: serde_json::Value::Object(Default::default()),
            fx_preset: String::new(),
            presets: Vec::new(),
            per_track: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Visualizer {
    pub enabled: bool,
    /// Renderer id from src/lib/viz/styles (unknown ids fall back to bars).
    pub style: String,
    /// 0.2 ..= 3.0
    pub sensitivity: f64,
    pub auto_gain: bool,
    /// Show the synced lyric line in full-screen mode.
    pub full_lyrics: bool,
    /// Strip height: CSS px when > 1, else a fraction of the content area.
    pub height: f64,
    /// Remembered strip height per style id.
    pub sizes: std::collections::HashMap<String, f64>,
    pub favorites: Vec<String>,
    /// Pick a random style (favorites first) on every new track.
    pub random_per_song: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Pet {
    pub enabled: bool,
    /// "shiba" | "kitsune" | "tanuki" | "redpanda" | "bunny" | "penguin" | "hamster" | "mochi" | "dragon" | "neko" | "ginger" | "shadow" | "mint"
    pub kind: String,
    /// Pixel scale (1 = 32 px).
    pub size: f64,
    /// Chases the mouse when it is near the player bar.
    pub chase_mouse: bool,
    /// Reacts to the music's mood (audio + title keywords + lyrics).
    pub mood_reactive: bool,
    /// Shows the detected mood under the pet settings.
    pub debug: bool,
    /// Smart mode: the pet comes and goes by itself instead of always being there.
    pub smart: bool,
}

impl Default for Pet {
    fn default() -> Self {
        Self { enabled: true, kind: "shiba".into(), size: 1.0, chase_mouse: true, mood_reactive: true, debug: false, smart: false }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Performance {
    /// No visualizer animation, a static pet, no pre-resolve of upcoming tracks.
    pub low_resource: bool,
    /// Visualizer frame cap: 30 or 60.
    pub viz_fps: u32,
}

impl Default for Performance {
    fn default() -> Self { Self { low_resource: false, viz_fps: 30 } }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MixSources {
    pub downloads: bool,
    pub liked: bool,
    pub favorites: bool,
    pub history: bool,
    pub server: bool,
}

impl Default for MixSources {
    fn default() -> Self { Self { downloads: true, liked: true, favorites: true, history: true, server: true } }
}

impl Default for Visualizer {
    fn default() -> Self {
        Self {
            enabled: true,
            style: "bars".into(),
            sensitivity: 1.0,
            auto_gain: true,
            full_lyrics: true,
            height: 140.0,
            sizes: Default::default(),
            favorites: Vec::new(),
            random_per_song: false,
        }
    }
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
            accent: "mint".into(),
            language: "en".into(),
            oauth_client_id: String::new(),
            volume: 0.8,
            auto_save_liked: true,
            translate_lyrics: true,
            lyrics_use_dualyrics: true,
            signin_browser: String::new(),
            cleanup: Default::default(),
            visualizer: Default::default(),
            pet: Default::default(),
            performance: Default::default(),
            mix: Default::default(),
            show_sponsors: true,
            sound: Default::default(),
            ai: Default::default(),
            backup: Default::default(),
            servers: vec![],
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
                    // v3: new default look (mint accent); the old default pink stays available in Settings.
                    if st.version < 3 && st.accent == "pomegranate" {
                        st.accent = "mint".into();
                    }
                    // v4: a non-cat pet (Shiba) is the new default; the cat stays selectable.
                    if st.version < 4 && st.pet.kind == "neko" {
                        st.pet.kind = "shiba".into();
                    }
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
