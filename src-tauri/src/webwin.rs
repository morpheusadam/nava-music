//! Extra WebView windows that load real Google/YouTube pages through the proxy:
//! "Sign in inside Nava" (cookie capture) and "Web mode" (music.youtube.com with ad blocking).
use std::sync::Arc;
use std::time::Duration;

use anyhow::{anyhow, Result};
use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

use crate::net::BROWSER_UA;
use crate::paths;
use crate::state::AppState;

pub const AD_SCRIPT: &str = include_str!("adblock.js");

fn browser_args(proxy: Option<String>) -> String {
    let mut a = String::from("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --autoplay-policy=no-user-gesture-required");
    if let Some(p) = proxy {
        a.push_str(&format!(" --proxy-server={p} --proxy-bypass-list=<-loopback>"));
    }
    a
}

/// Reads youtube.com cookies from a window and stores them as the cookie session.
pub async fn capture_cookies(app: &AppHandle, label: &str) -> Result<()> {
    let win = app.get_webview_window(label).ok_or_else(|| anyhow!("window is closed"))?;
    let url = url::Url::parse("https://music.youtube.com/")?;
    let cookies = win.cookies_for_url(url)?;
    let header = cookies
        .iter()
        .map(|c| format!("{}={}", c.name(), c.value()))
        .collect::<Vec<_>>()
        .join("; ");
    let st = app.state::<Arc<AppState>>();
    st.auth.set_cookies(header)?;
    Ok(())
}

fn hook_page_load(label: &'static str, close_after_login: bool) -> impl Fn(tauri::WebviewWindow, tauri::webview::PageLoadPayload<'_>) + Send + Sync + 'static {
    move |wv, payload| {
        if payload.event() != PageLoadEvent::Finished {
            return;
        }
        let host = payload.url().host_str().unwrap_or_default().to_string();
        if host != "music.youtube.com" {
            return;
        }
        let app = wv.app_handle().clone();
        tauri::async_runtime::spawn(async move {
            // Cookies are written slightly after navigation completes.
            tokio::time::sleep(Duration::from_millis(1500)).await;
            let already = app.state::<Arc<AppState>>().auth.status().signed_in;
            match capture_cookies(&app, label).await {
                Ok(()) => {
                    if close_after_login {
                        let _ = app.emit("toast", "Signed in inside Nava");
                        if let Some(w) = app.get_webview_window(label) {
                            let _ = w.close();
                        }
                    }
                }
                Err(e) => {
                    if !already {
                        tracing::debug!("cookie capture: {e}");
                    }
                }
            }
        });
    }
}

pub fn open_signin(app: &AppHandle) -> Result<()> {
    if let Some(w) = app.get_webview_window("signin") {
        let _ = w.show();
        let _ = w.set_focus();
        return Ok(());
    }
    let st = app.state::<Arc<AppState>>();
    let url = "https://accounts.google.com/ServiceLogin?service=youtube&continue=https%3A%2F%2Fmusic.youtube.com%2F";
    WebviewWindowBuilder::new(app, "signin", WebviewUrl::External(url.parse()?))
        .title("Sign in to YouTube Music - Nava")
        .inner_size(520.0, 720.0)
        .center()
        .user_agent(BROWSER_UA)
        .data_directory(paths::webview_yt_dir())
        .additional_browser_args(&browser_args(st.net.proxy_url()))
        .on_page_load(hook_page_load("signin", true))
        .build()?;
    Ok(())
}

pub fn open_webmode(app: &AppHandle) -> Result<()> {
    if let Some(w) = app.get_webview_window("webmode") {
        let _ = w.show();
        let _ = w.set_focus();
        return Ok(());
    }
    let st = app.state::<Arc<AppState>>();
    WebviewWindowBuilder::new(app, "webmode", WebviewUrl::External("https://music.youtube.com/".parse()?))
        .title("YouTube Music (Web mode) - Nava")
        .inner_size(1200.0, 800.0)
        .center()
        .user_agent(BROWSER_UA)
        .data_directory(paths::webview_yt_dir())
        .additional_browser_args(&browser_args(st.net.proxy_url()))
        .initialization_script(AD_SCRIPT)
        .on_page_load(hook_page_load("webmode", false))
        .build()?;
    Ok(())
}
