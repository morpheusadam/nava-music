// Hide the console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod auth;
mod browser_signin;
mod history;
mod library;
mod cache;
mod commands;
mod downloads;
mod innertube;
mod lyrics;
mod media;
mod net;
mod paths;
mod player;
mod server;
mod settings;
mod state;
mod webwin;

use std::sync::Arc;

use parking_lot::RwLock;
use rand::Rng;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};

use crate::state::AppState;

fn init_logging() -> Option<tracing_appender::non_blocking::WorkerGuard> {
    let appender = tracing_appender::rolling::daily(paths::logs_dir(), "nava.log");
    let (nb, guard) = tracing_appender::non_blocking(appender);
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info,hyper=warn,reqwest=warn,tao=warn,wry=warn"));
    let ok = tracing_subscriber::fmt().with_env_filter(filter).with_ansi(false).with_writer(nb).try_init().is_ok();
    std::panic::set_hook(Box::new(|info| {
        tracing::error!("PANIC: {info}");
    }));
    ok.then_some(guard)
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "Show Nava", true, None::<&str>)?;
    let toggle = MenuItem::with_id(app, "toggle", "Play / Pause", true, None::<&str>)?;
    let next = MenuItem::with_id(app, "next", "Next", true, None::<&str>)?;
    let prev = MenuItem::with_id(app, "previous", "Previous", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Nava", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &toggle, &next, &prev, &sep, &quit])?;
    let mut builder = TrayIconBuilder::with_id("nava-tray")
        .tooltip("Nava")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => show_main(app),
            "quit" => app.exit(0),
            other => {
                let _ = app.emit("media-control", other.to_string());
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

fn main() {
    let _guard = init_logging();
    tracing::info!("Nava {} starting", env!("CARGO_PKG_VERSION"));

    let mut s = settings::Settings::load();
    if s.proxies.is_empty() {
        net::merge_profiles(&mut s, net::default_profiles());
        s.save();
    }
    let settings = Arc::new(RwLock::new(s));

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| show_main(app)))
        .setup(move |app| {
            let handle = app.handle().clone();
            let net = Arc::new(net::Net::new(settings.clone()));
            net.set_app(handle.clone());
            let auth = Arc::new(auth::Auth::new(net.clone(), settings.clone()));
            auth.set_app(handle.clone());
            let cache = Arc::new(cache::Cache::open(net.clone(), settings.clone())?);
            cache.set_app(handle.clone());
            let downloads = Arc::new(downloads::Downloads::new());

            let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
            listener.set_nonblocking(true)?;
            let port = listener.local_addr()?.port();
            let token: String = rand::thread_rng().sample_iter(&rand::distributions::Alphanumeric).take(32).map(char::from).collect();

            let state = Arc::new(AppState {
                settings: settings.clone(),
                net: net.clone(),
                auth: auth.clone(),
                yt: innertube::InnerTube::new(net.clone(), auth.clone()),
                cache,
                downloads: downloads.clone(),
                library: Arc::new(library::Library::open()?),
                port,
                token,
            });
            downloads.init(handle.clone(), &state);
            app.manage(state.clone());
            tauri::async_runtime::spawn(server::serve(listener, state.clone()));
            tracing::info!("loopback server on 127.0.0.1:{port}");
            tracing::debug!("loopback token {}", state.token);

            // Incremental local-library rescan in the background.
            let st3 = state.clone();
            tauri::async_runtime::spawn_blocking(move || {
                let folders = commands::scan_folders(&st3.settings.read());
                st3.library.scan(&folders);
            });

            // Daily Smart cleanup (soft: removed songs go to "Removed by cleanup" for 60 days).
            let st4 = state.clone();
            let h4 = handle.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_secs(20)).await;
                let n = commands::run_cleanup(&st4, false).await;
                if n > 0 {
                    use tauri::Emitter;
                    let _ = h4.emit("cleanup-done", n);
                }
            });

            // Startup proxy health check with failover.
            let st2 = state.clone();
            tauri::async_runtime::spawn(async move {
                let active = st2.settings.read().active_profile().cloned();
                if let Some(p) = active {
                    let t = net::test_profile(&p).await;
                    tracing::info!("proxy {} test: ok={} geo_ok={} stream_ok={} {}ms {:?}", p.name, t.ok, t.geo_ok, t.stream_ok, t.latency_ms, t.error);
                    if (!t.ok || !t.geo_ok || !t.stream_ok) && st2.settings.read().auto_failover {
                        st2.net.failover().await;
                    }
                }
            });

            if let Err(e) = setup_tray(&handle) {
                tracing::warn!("tray icon failed: {e}");
            }
            media::init(&handle);
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    let to_tray = window.state::<Arc<AppState>>().settings.read().close_to_tray;
                    if to_tray {
                        api.prevent_close();
                        let _ = window.hide();
                    } else {
                        window.app_handle().exit(0);
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::bootstrap,
            commands::search,
            commands::search_suggestions,
            commands::home,
            commands::album,
            commands::playlist,
            commands::artist,
            commands::up_next,
            commands::lyrics,
            commands::lyrics_translate,
            commands::local_scan,
            commands::local_tracks,
            commands::local_count,
            commands::playlists_list,
            commands::playlist_create,
            commands::playlist_rename,
            commands::playlist_delete,
            commands::playlist_get,
            commands::playlist_add,
            commands::playlist_remove,
            commands::playlist_move,
            commands::prepare_track,
            commands::prefetch,
            commands::cache_stats,
            commands::cached_tracks,
            commands::cached_ids,
            commands::clear_cache,
            commands::save_settings,
            commands::proxy_detect,
            commands::proxy_test,
            commands::auth_device_start,
            commands::auth_cancel,
            commands::auth_status,
            commands::auth_sign_out,
            commands::signin_browser_start,
            commands::signin_browsers,
            commands::history_record,
            commands::last_listened,
            commands::favorites_list,
            commands::favorite_ids,
            commands::favorite_set,
            commands::keep_ids,
            commands::keep_set,
            commands::downloaded_tracks,
            commands::reveal_track,
            commands::cleanup_run,
            commands::cleanup_removed,
            commands::cleanup_restore,
            commands::signin_browser_import,
            commands::account_name,
            commands::liked_ids,
            commands::like_track,
            commands::sync_liked_mp3,
            commands::open_signin_window,
            commands::capture_signin,
            commands::open_web_mode,
            commands::liked_songs,
            commands::library_playlists,
            commands::rate_track,
            commands::download_tracks,
            commands::downloads_list,
            commands::downloads_clear,
            commands::open_path,
            commands::media_update,
            commands::media_state,
            commands::log_frontend,
        ])
        .run(tauri::generate_context!())
        .unwrap_or_else(|e| tracing::error!("tauri runtime error: {e}"));
}
