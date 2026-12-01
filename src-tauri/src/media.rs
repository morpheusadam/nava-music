//! Windows System Media Transport Controls (media keys + Win11 media flyout) via souvlaki.
//! All SMTC objects live on the UI thread.
use std::cell::RefCell;
use std::time::Duration;

use serde::Deserialize;
use souvlaki::{MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig};
use tauri::{AppHandle, Emitter, Manager};

thread_local! {
    static CONTROLS: RefCell<Option<MediaControls>> = const { RefCell::new(None) };
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NowPlaying {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub cover_path: Option<String>,
    pub duration: Option<f64>,
}

pub fn init(app: &AppHandle) {
    let Some(win) = app.get_webview_window("main") else { return };
    let hwnd = match win.hwnd() {
        Ok(h) => h.0 as isize,
        Err(e) => {
            tracing::warn!("no hwnd for SMTC: {e}");
            return;
        }
    };
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let config = PlatformConfig { dbus_name: "nava", display_name: "Nava", hwnd: Some(hwnd as *mut std::ffi::c_void) };
        match MediaControls::new(config) {
            Ok(mut c) => {
                let h = handle.clone();
                let res = c.attach(move |e: MediaControlEvent| {
                    let action = match e {
                        MediaControlEvent::Play => "play",
                        MediaControlEvent::Pause => "pause",
                        MediaControlEvent::Toggle => "toggle",
                        MediaControlEvent::Next => "next",
                        MediaControlEvent::Previous => "previous",
                        MediaControlEvent::Stop => "pause",
                        _ => return,
                    };
                    let _ = h.emit("media-control", action);
                });
                if let Err(e) = res {
                    tracing::warn!("SMTC attach failed: {e:?}");
                }
                CONTROLS.with(|cell| *cell.borrow_mut() = Some(c));
                tracing::info!("SMTC ready");
            }
            Err(e) => tracing::warn!("SMTC unavailable: {e:?}"),
        }
    });
}

pub fn set_metadata(app: &AppHandle, np: NowPlaying) {
    let _ = app.run_on_main_thread(move || {
        CONTROLS.with(|cell| {
            if let Some(c) = cell.borrow_mut().as_mut() {
                let cover = np.cover_path.as_ref().map(|p| format!("file://{p}"));
                let r = c.set_metadata(MediaMetadata {
                    title: Some(&np.title),
                    artist: Some(&np.artist),
                    album: Some(&np.album),
                    cover_url: cover.as_deref(),
                    duration: np.duration.filter(|d| d.is_finite() && *d > 0.0).map(Duration::from_secs_f64),
                });
                if let Err(e) = r {
                    tracing::debug!("SMTC metadata: {e:?}");
                }
            }
        })
    });
}

pub fn set_playback(app: &AppHandle, playing: bool, position: f64) {
    let _ = app.run_on_main_thread(move || {
        CONTROLS.with(|cell| {
            if let Some(c) = cell.borrow_mut().as_mut() {
                let progress = if position.is_finite() && position >= 0.0 { Some(MediaPosition(Duration::from_secs_f64(position))) } else { None };
                let pb = if playing { MediaPlayback::Playing { progress } } else { MediaPlayback::Paused { progress } };
                let _ = c.set_playback(pb);
            }
        })
    });
}
