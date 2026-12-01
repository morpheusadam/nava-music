//! Well-known directories used by Nava.
use std::path::PathBuf;

fn ensure(p: PathBuf) -> PathBuf {
    let _ = std::fs::create_dir_all(&p);
    p
}

/// `%LOCALAPPDATA%\Nava`
pub fn local_root() -> PathBuf {
    ensure(
        dirs::data_local_dir()
            .unwrap_or_else(std::env::temp_dir)
            .join("Nava"),
    )
}

/// `%APPDATA%\Nava`
pub fn roaming_root() -> PathBuf {
    ensure(dirs::config_dir().unwrap_or_else(local_root).join("Nava"))
}

pub fn audio_cache_dir() -> PathBuf {
    ensure(local_root().join("cache").join("audio"))
}

pub fn image_cache_dir() -> PathBuf {
    ensure(local_root().join("cache").join("img"))
}

pub fn logs_dir() -> PathBuf {
    ensure(local_root().join("logs"))
}

pub fn db_path() -> PathBuf {
    local_root().join("nava.db")
}

pub fn settings_path() -> PathBuf {
    roaming_root().join("settings.json")
}

pub fn webview_yt_dir() -> PathBuf {
    ensure(local_root().join("webview-yt"))
}

pub fn cookies_path() -> PathBuf {
    local_root().join("yt-cookies.bin")
}

pub fn default_download_dir() -> PathBuf {
    dirs::audio_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join("Music")))
        .unwrap_or_else(std::env::temp_dir)
        .join("Nava")
}
