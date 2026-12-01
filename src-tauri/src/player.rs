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
    pub loudness_db: Option<f64>,
    pub source: &'static str,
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
        "saver" => "249/250/251/worstaudio",
        "high" => "251/140/250/bestaudio",
        _ => "250/251/249/bestaudio",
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

/// Resolves a stream; on a YouTube bot-check it fails over to a proxy that can stream and retries once.
pub async fn resolve(net: &Net, video_id: &str, quality: &str, allow_native: bool) -> Result<StreamInfo> {
    match resolve_once(net, video_id, quality, allow_native).await {
        Err(e) if is_bot_check(&e.to_string()) && net.auto_failover() => {
            tracing::warn!("bot-check on {} - trying another proxy", net.active_name());
            if net.failover().await.is_some() {
                return resolve_once(net, video_id, quality, allow_native).await;
            }
            Err(anyhow!("YouTube blocked this proxy exit (bot check). Switch to another proxy in Settings > Network."))
        }
        r => r,
    }
}

async fn resolve_once(net: &Net, video_id: &str, quality: &str, allow_native: bool) -> Result<StreamInfo> {
    if allow_native {
        for c in CLIENTS {
            match native(net, c, video_id, quality).await {
                Ok(s) => {
                    tracing::info!("resolved {video_id} via {} itag {}", c.name, s.itag);
                    return Ok(s);
                }
                Err(e) => tracing::warn!("{} player failed for {video_id}: {e}", c.name),
            }
        }
    }
    let s = ytdlp(net.proxy_url(), video_id, quality).await?;
    tracing::info!("resolved {video_id} via yt-dlp itag {}", s.itag);
    Ok(s)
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
    let loudness = v.pointer("/playerConfig/audioConfig/loudnessDb").and_then(Value::as_f64);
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
        loudness_db: loudness,
        source: "native",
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
    let mut cmd = hidden_command("yt-dlp");
    cmd.args(["-j", "--no-warnings", "--no-playlist", "-f", ytdlp_format(quality)]);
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
    cmd.arg(format!("https://music.youtube.com/watch?v={video_id}"));
    let out = tokio::time::timeout(Duration::from_secs(60), cmd.output())
        .await
        .map_err(|_| anyhow!("yt-dlp timed out"))?
        .map_err(|e| anyhow!("yt-dlp not available: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(anyhow!("yt-dlp failed: {}", err.lines().last().unwrap_or("unknown error")));
    }
    let v: Value = serde_json::from_slice(&out.stdout)?;
    let url = v.get("url").and_then(Value::as_str).ok_or_else(|| anyhow!("yt-dlp gave no url"))?.to_string();
    let ext = v.get("ext").and_then(Value::as_str).unwrap_or("webm");
    let mime = if ext == "m4a" || ext == "mp4" { "audio/mp4" } else { "audio/webm" }.to_string();
    let headers = v
        .get("http_headers")
        .and_then(Value::as_object)
        .map(|m| m.iter().filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string()))).collect())
        .unwrap_or_default();
    Ok(StreamInfo {
        url,
        itag: v.get("format_id").and_then(Value::as_str).and_then(|s| s.parse().ok()).unwrap_or(0),
        mime,
        content_length: v.get("filesize").and_then(Value::as_u64),
        headers,
        loudness_db: None,
        source: "yt-dlp",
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
}
