//! Warm yt-dlp worker: one long-lived Python process (resources/ytdlp_worker.py) that imports yt_dlp once and
//! keeps player JS, challenge solutions and connections warm. JSON lines over stdin/stdout, replies matched by id.
//! Cookies travel only through the pipe (never to disk). Falls back to spawning yt-dlp when Python is missing.
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{anyhow, Result};
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::oneshot;

const SCRIPT: &str = include_str!("../resources/ytdlp_worker.py");

type Pending = Arc<parking_lot::Mutex<HashMap<u64, oneshot::Sender<Value>>>>;

struct Worker {
    stdin: tokio::process::ChildStdin,
    pending: Pending,
    alive: Arc<std::sync::atomic::AtomicBool>,
    _child: tokio::process::Child,
}

static W: tokio::sync::Mutex<Option<Worker>> = tokio::sync::Mutex::const_new(None);
static NEXT: AtomicU64 = AtomicU64::new(1);
/// Set after Python / yt_dlp turned out to be missing: stop retrying for this session.
static BROKEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn usable() -> bool {
    !BROKEN.load(Ordering::Relaxed)
}

async fn start() -> Result<Worker> {
    let path = crate::paths::local_root().join("ytdlp_worker.py");
    if std::fs::read_to_string(&path).ok().as_deref() != Some(SCRIPT) {
        std::fs::write(&path, SCRIPT)?;
    }
    let mut last = anyhow!("python not found");
    for py in ["python", "py"] {
        let mut cmd = crate::player::hidden_command(py);
        if py == "py" {
            cmd.arg("-3");
        }
        cmd.arg("-u").arg(&path).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
        cmd.env("PYTHONIOENCODING", "utf-8");
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                last = anyhow!("{py}: {e}");
                continue;
            }
        };
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else { continue };
        let mut lines = BufReader::new(stdout).lines();
        let ready = tokio::time::timeout(Duration::from_secs(20), lines.next_line()).await;
        let Ok(Ok(Some(first))) = ready else {
            last = anyhow!("{py}: worker did not start (is yt_dlp installed for this Python?)");
            continue;
        };
        let v: Value = serde_json::from_str(&first).unwrap_or_default();
        let ver = v.get("ready").and_then(|x| x.as_str()).unwrap_or("?").to_string();
        tracing::info!("yt-dlp worker ready ({py}, yt-dlp {ver})");
        let pending: Pending = Default::default();
        let alive = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let (p2, a2) = (pending.clone(), alive.clone());
        tokio::spawn(async move {
            while let Ok(Some(l)) = lines.next_line().await {
                let Ok(v) = serde_json::from_str::<Value>(&l) else { continue };
                if let Some(id) = v.get("id").and_then(Value::as_u64) {
                    if let Some(tx) = p2.lock().remove(&id) {
                        let _ = tx.send(v);
                    }
                }
            }
            a2.store(false, Ordering::Relaxed);
            p2.lock().clear(); // waiting callers see a closed channel
            tracing::warn!("yt-dlp worker exited");
        });
        return Ok(Worker { stdin, pending, alive, _child: child });
    }
    Err(last)
}

/// Starts the worker process (Python + yt_dlp import) if it is not running. `player::warm` then runs one
/// extraction per stream lane with the real format, so the first real request finds warm instances.
pub async fn ensure_started() -> bool {
    let mut g = W.lock().await;
    if g.as_ref().is_some_and(|w| !w.alive.load(Ordering::Relaxed)) {
        *g = None;
    }
    if g.is_none() && usable() {
        match start().await {
            Ok(w) => *g = Some(w),
            Err(e) => {
                tracing::warn!("yt-dlp worker unavailable: {e}");
                BROKEN.store(true, Ordering::Relaxed);
            }
        }
    }
    g.is_some()
}

/// True while the worker process is running (it exits on its own after 30 idle minutes).
pub fn alive() -> bool {
    W.try_lock().map_or(true, |g| g.as_ref().is_some_and(|w| w.alive.load(Ordering::Relaxed)))
}

/// One extraction through the warm worker. Returns the worker's reply object (`ok`, `url`, `ext`, ...).
pub async fn extract(proxy: Option<&str>, video_id: &str, format: &str, cookies: Option<&str>, extractor_args: Option<Value>) -> Result<Value> {
    if !usable() {
        return Err(anyhow!("worker unavailable"));
    }
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let (tx, rx) = oneshot::channel();
    {
        let mut g = W.lock().await;
        if g.as_ref().is_some_and(|w| !w.alive.load(Ordering::Relaxed)) {
            *g = None;
        }
        if g.is_none() {
            match start().await {
                Ok(w) => *g = Some(w),
                Err(e) => {
                    BROKEN.store(true, Ordering::Relaxed);
                    return Err(e);
                }
            }
        }
        let w = g.as_mut().expect("worker");
        let mut req = json!({ "id": id, "video": video_id, "format": format });
        if let Some(p) = proxy {
            req["proxy"] = json!(p);
        }
        if let Some(c) = cookies {
            req["cookies"] = json!(c);
        }
        if let Some(ea) = extractor_args {
            req["extractor_args"] = ea;
        }
        let mut rt = serde_json::Map::new();
        if let Some(d) = crate::player::deno_path() {
            rt.insert("deno".into(), json!(d.display().to_string()));
        }
        if let Some(b) = dirs::home_dir().map(|h| h.join(".bun").join("bin").join("bun.exe")).filter(|p| p.is_file()) {
            rt.insert("bun".into(), json!(b.display().to_string()));
        }
        req["runtimes"] = Value::Object(rt);
        w.pending.lock().insert(id, tx);
        let line = format!("{req}\n");
        if let Err(e) = w.stdin.write_all(line.as_bytes()).await.and(w.stdin.flush().await) {
            w.pending.lock().remove(&id);
            *g = None;
            return Err(anyhow!("worker pipe: {e}"));
        }
    }
    let v = rx.await.map_err(|_| anyhow!("yt-dlp worker stopped"))?;
    if v.get("ok").and_then(Value::as_bool) == Some(true) {
        Ok(v)
    } else {
        Err(anyhow!("yt-dlp failed: {}", v.get("error").and_then(Value::as_str).unwrap_or("unknown error")))
    }
}
