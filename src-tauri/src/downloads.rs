//! Download queue: cache first (instant export if already cached), then ffmpeg
//! remux/encode into the music folder and tag with lofty (title/artist/album/cover).
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock, Weak};

use anyhow::{anyhow, Result};
use parking_lot::Mutex;
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tokio::sync::Semaphore;

use crate::cache::Cache;
use crate::innertube::Item;
use crate::player::hidden_command;
use crate::state::AppState;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadItem {
    pub id: String,
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub thumbnail: Option<String>,
    pub format: String,
    /// queued | downloading | converting | done | error
    pub status: String,
    pub progress: f64,
    pub path: Option<String>,
    pub error: Option<String>,
}

pub struct Downloads {
    items: Mutex<Vec<DownloadItem>>,
    sem: Arc<Semaphore>,
    app: OnceLock<AppHandle>,
    state: OnceLock<Weak<AppState>>,
}

pub fn sanitize(s: &str) -> String {
    let cleaned: String = s
        .chars()
        .map(|c| if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control() { '_' } else { c })
        .collect();
    let t = cleaned.trim().trim_end_matches('.').trim();
    let t: String = t.chars().take(120).collect();
    if t.is_empty() { "track".into() } else { t }
}

impl Downloads {
    pub fn new() -> Self {
        Self { items: Mutex::new(vec![]), sem: Arc::new(Semaphore::new(2)), app: OnceLock::new(), state: OnceLock::new() }
    }

    pub fn init(&self, app: AppHandle, state: &Arc<AppState>) {
        let _ = self.app.set(app);
        let _ = self.state.set(Arc::downgrade(state));
    }

    pub fn list(&self) -> Vec<DownloadItem> {
        self.items.lock().clone()
    }

    pub fn clear_finished(&self) {
        self.items.lock().retain(|d| d.status != "done" && d.status != "error");
    }

    fn update<F: FnOnce(&mut DownloadItem)>(&self, id: &str, f: F) {
        let snapshot = {
            let mut items = self.items.lock();
            let Some(d) = items.iter_mut().find(|d| d.id == id) else { return };
            f(d);
            d.clone()
        };
        if let Some(app) = self.app.get() {
            let _ = app.emit("download-progress", snapshot);
        }
    }

    pub fn enqueue(self: &Arc<Self>, tracks: Vec<Item>, format: &str) -> usize {
        self.enqueue_to(tracks, format, None, false)
    }

    /// `subdir`: folder under the download dir (e.g. "Liked"); `skip_existing`: don't redo files already exported.
    pub fn enqueue_to(self: &Arc<Self>, tracks: Vec<Item>, format: &str, subdir: Option<&str>, skip_existing: bool) -> usize {
        let mut n = 0;
        for t in tracks {
            let Some(vid) = t.video_id.clone() else { continue };
            let id = format!("{vid}-{}-{}", format, crate::auth::now());
            let d = DownloadItem {
                id: id.clone(),
                video_id: vid,
                title: t.title.clone(),
                artist: t.artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", "),
                thumbnail: t.thumbnail.clone(),
                format: format.to_string(),
                status: "queued".into(),
                progress: 0.0,
                path: None,
                error: None,
            };
            self.items.lock().push(d.clone());
            if let Some(app) = self.app.get() {
                let _ = app.emit("download-progress", d);
            }
            let me = self.clone();
            let fmt = format.to_string();
            let sub = subdir.map(str::to_string);
            tauri::async_runtime::spawn(async move {
                let Ok(_permit) = me.sem.clone().acquire_owned().await else { return };
                let res = me.run(&id, &t, &fmt, sub.as_deref(), skip_existing).await;
                match res {
                    Ok(path) => me.update(&id, |d| {
                        d.status = "done".into();
                        d.progress = 1.0;
                        d.path = Some(path.to_string_lossy().into_owned());
                    }),
                    Err(e) => {
                        tracing::error!("download failed: {e}");
                        me.update(&id, |d| {
                            d.status = "error".into();
                            d.error = Some(e.to_string());
                        })
                    }
                }
            });
            n += 1;
        }
        n
    }

    async fn run(&self, id: &str, t: &Item, format: &str, subdir: Option<&str>, skip_existing: bool) -> Result<PathBuf> {
        let st = self.state.get().and_then(|w| w.upgrade()).ok_or_else(|| anyhow!("app is shutting down"))?;
        let vid = t.video_id.clone().unwrap_or_default();
        let mut dir = PathBuf::from(st.settings.read().download_dir.clone());
        if let Some(s) = subdir {
            dir = dir.join(s);
        }
        let artist = t.artists.first().map(|a| a.name.clone()).unwrap_or_default();
        let base = if artist.is_empty() { sanitize(&t.title) } else { sanitize(&format!("{artist} - {}", t.title)) };
        if skip_existing && format == "mp3" {
            let existing = dir.join(format!("{base}.mp3"));
            if existing.exists() {
                return Ok(existing);
            }
        }
        st.cache.upsert_meta(t);
        self.update(id, |d| d.status = "downloading".into());
        let cache: Arc<Cache> = st.cache.clone();
        let cached = cache
            .ensure_complete(&vid, |p| {
                self.update(id, |d| d.progress = p * 0.9);
            })
            .await?;
        self.update(id, |d| {
            d.status = "converting".into();
            d.progress = 0.92;
        });
        std::fs::create_dir_all(&dir)?;
        let is_mp4 = cached.mime.contains("mp4");
        let ext = match (format, is_mp4) {
            ("mp3", _) => "mp3",
            (_, true) => "m4a",
            _ => "opus",
        };
        let out = dir.join(format!("{base}.{ext}"));
        let mut cmd = hidden_command("ffmpeg");
        cmd.args(["-hide_banner", "-loglevel", "error", "-y", "-i"]).arg(&cached.path).args(["-vn", "-map", "0:a:0"]);
        if ext == "mp3" {
            cmd.args(["-c:a", "libmp3lame", "-b:a", "320k"]);
        } else {
            cmd.args(["-c:a", "copy"]);
        }
        cmd.arg(&out);
        let o = cmd.output().await.map_err(|e| anyhow!("ffmpeg not available: {e}"))?;
        if !o.status.success() {
            return Err(anyhow!("ffmpeg failed: {}", String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or("")));
        }
        let cover = match t.thumbnail.as_deref() {
            Some(u) => crate::server::fetch_image(&st, u).await.ok().and_then(|p| std::fs::read(p).ok()),
            None => None,
        };
        if let Err(e) = write_tags(&out, t, cover) {
            tracing::warn!("tagging failed for {}: {e}", out.display());
        }
        Ok(out)
    }
}

pub fn write_tags(path: &Path, t: &Item, cover: Option<Vec<u8>>) -> Result<()> {
    use lofty::config::WriteOptions;
    use lofty::picture::{MimeType, Picture, PictureType};
    use lofty::prelude::*;
    use lofty::tag::Tag;

    let mut tagged = lofty::read_from_path(path)?;
    if tagged.primary_tag().is_none() {
        let tt = tagged.primary_tag_type();
        tagged.insert_tag(Tag::new(tt));
    }
    let tag = tagged.primary_tag_mut().ok_or_else(|| anyhow!("no tag"))?;
    tag.set_title(t.title.clone());
    let artists = t.artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", ");
    if !artists.is_empty() {
        tag.set_artist(artists);
    }
    if let Some(a) = &t.album {
        tag.set_album(a.name.clone());
    }
    tag.insert_text(ItemKey::Comment, format!("https://music.youtube.com/watch?v={}", t.video_id.clone().unwrap_or_default()));
    if let Some(bytes) = cover {
        let mime = match crate::server::sniff_mime(&bytes) {
            "image/png" => MimeType::Png,
            _ => MimeType::Jpeg,
        };
        tag.push_picture(Picture::new_unchecked(PictureType::CoverFront, Some(mime), None, bytes));
    }
    tag.save_to_path(path, WriteOptions::default())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sanitizes() {
        assert_eq!(sanitize("AC/DC: Back?"), "AC_DC_ Back_");
        assert_eq!(sanitize("  ..."), "track");
    }
}
