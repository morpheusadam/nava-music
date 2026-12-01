//! "Sign in with Google" through the user's default Windows browser: open the YouTube login
//! page there, then import the youtube.com session cookies with yt-dlp --cookies-from-browser.
//! Cookie values are never logged; the temporary cookie file is always deleted.
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{anyhow, Result};
use serde::Serialize;

use crate::paths;
use crate::player::hidden_command;

pub const LOGIN_URL: &str = "https://accounts.google.com/ServiceLogin?service=youtube&continue=https://music.youtube.com";

/// Only the cookies YouTube needs for an authenticated session.
const KEEP: &[&str] = &[
    "SID", "HSID", "SSID", "APISID", "SAPISID", "__Secure-1PAPISID", "__Secure-3PAPISID",
    "__Secure-1PSID", "__Secure-3PSID", "__Secure-1PSIDTS", "__Secure-3PSIDTS", "__Secure-1PSIDCC",
    "__Secure-3PSIDCC", "SIDCC", "LOGIN_INFO", "PREF", "VISITOR_INFO1_LIVE",
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DefaultBrowser {
    pub prog_id: String,
    pub name: String,
    /// yt-dlp --cookies-from-browser name, when supported.
    pub ytdlp: Option<String>,
}

fn map_prog_id(prog_id: &str) -> (&'static str, Option<&'static str>) {
    let p = prog_id.to_ascii_lowercase();
    if p.starts_with("msedge") { ("Microsoft Edge", Some("edge")) }
    else if p.starts_with("chromehtml") { ("Google Chrome", Some("chrome")) }
    else if p.starts_with("firefox") { ("Firefox", Some("firefox")) }
    else if p.starts_with("brave") { ("Brave", Some("brave")) }
    else if p.starts_with("opera") { ("Opera", Some("opera")) }
    else if p.starts_with("vivaldi") { ("Vivaldi", Some("vivaldi")) }
    else if p.starts_with("chromium") { ("Chromium", Some("chromium")) }
    else { ("your browser", None) }
}

/// Reads HKCU\...\UrlAssociations\https\UserChoice\ProgId.
pub fn default_browser() -> DefaultBrowser {
    let mut cmd = std::process::Command::new("reg");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let prog_id = cmd
        .args(["query", r"HKCU\Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https\UserChoice", "/v", "ProgId"])
        .output()
        .ok()
        .and_then(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .find(|l| l.contains("REG_SZ"))
                .and_then(|l| l.split("REG_SZ").nth(1))
                .map(|s| s.trim().to_string())
        })
        .unwrap_or_default();
    let (name, ytdlp) = map_prog_id(&prog_id);
    DefaultBrowser { prog_id, name: name.into(), ytdlp: ytdlp.map(Into::into) }
}

/// An installed browser Nava can launch directly (and maybe read cookies from).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserInfo {
    pub id: String,
    pub name: String,
    pub exe: String,
    /// yt-dlp --cookies-from-browser name, when supported.
    pub ytdlp: Option<String>,
}

const KNOWN: &[(&str, &str, &str, Option<&str>)] = &[
    ("chrome", "Google Chrome", "chrome.exe", Some("chrome")),
    ("edge", "Microsoft Edge", "msedge.exe", Some("edge")),
    ("brave", "Brave", "brave.exe", Some("brave")),
    ("firefox", "Firefox", "firefox.exe", Some("firefox")),
    ("opera", "Opera", "opera.exe", Some("opera")),
    ("vivaldi", "Vivaldi", "vivaldi.exe", Some("vivaldi")),
];

fn reg_default(key: &str) -> Option<String> {
    let mut cmd = std::process::Command::new("reg");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let o = cmd.args(["query", key, "/ve"]).output().ok()?;
    let s = String::from_utf8_lossy(&o.stdout).to_string();
    let v = s.lines().find(|l| l.contains("REG_SZ") || l.contains("REG_EXPAND_SZ"))?;
    let v = v.split("REG_SZ").nth(1).or_else(|| v.split("REG_EXPAND_SZ").nth(1))?;
    let v = v.trim().trim_matches('"').to_string();
    (!v.is_empty()).then_some(v)
}

/// Installed browsers from the App Paths registry (HKCU then HKLM) plus common install folders.
pub fn installed_browsers() -> Vec<BrowserInfo> {
    let local = std::env::var("LOCALAPPDATA").unwrap_or_default();
    let mut out = vec![];
    for (id, name, exe, ytdlp) in KNOWN {
        let mut found = None;
        for hive in ["HKCU", "HKLM"] {
            if let Some(p) = reg_default(&format!(r"{hive}\SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\{exe}")) {
                if std::path::Path::new(&p).exists() {
                    found = Some(p);
                    break;
                }
            }
        }
        if found.is_none() {
            let guesses: Vec<String> = match *id {
                "brave" => vec![r"C:\Program Files\BraveSoftware\Brave-Browser\Application\brave.exe".into(), format!(r"{local}\BraveSoftware\Brave-Browser\Application\brave.exe")],
                "opera" => vec![format!(r"{local}\Programs\Opera\opera.exe"), format!(r"{local}\Programs\Opera\launcher.exe")],
                "vivaldi" => vec![format!(r"{local}\Vivaldi\Application\vivaldi.exe")],
                "chrome" => vec![format!(r"{local}\Google\Chrome\Application\chrome.exe")],
                _ => vec![],
            };
            found = guesses.into_iter().find(|g| std::path::Path::new(g).exists());
        }
        if let Some(exe) = found {
            out.push(BrowserInfo { id: id.to_string(), name: name.to_string(), exe, ytdlp: ytdlp.map(Into::into) });
        }
    }
    out
}

/// The browser used for sign-in: the saved choice, else Chrome when installed, else the Windows default.
pub fn pick_browser(saved: &str) -> Option<BrowserInfo> {
    let list = installed_browsers();
    if let Some(b) = list.iter().find(|b| b.id == saved) {
        return Some(b.clone());
    }
    if let Some(b) = list.iter().find(|b| b.id == "chrome") {
        return Some(b.clone());
    }
    let def = default_browser();
    list.into_iter().find(|b| Some(b.id.as_str()) == def.ytdlp.as_deref().map(|y| if y == "edge" { "edge" } else { y }))
}

/// Chromium "User Data" folder for a browser id (for the active-profile lookup).
fn user_data_dir(id: &str) -> Option<std::path::PathBuf> {
    let local = std::path::PathBuf::from(std::env::var("LOCALAPPDATA").ok()?);
    let p = match id {
        "chrome" => local.join(r"Google\Chrome\User Data"),
        "edge" => local.join(r"Microsoft\Edge\User Data"),
        "brave" => local.join(r"BraveSoftware\Brave-Browser\User Data"),
        "vivaldi" => local.join(r"Vivaldi\User Data"),
        _ => return None,
    };
    p.exists().then_some(p)
}

/// The profile folder the browser used last (Local State -> profile.last_used), else "Default".
pub fn active_profile(id: &str) -> Option<String> {
    let dir = user_data_dir(id)?;
    let ls = std::fs::read_to_string(dir.join("Local State")).ok();
    let last = ls
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v.pointer("/profile/last_used").and_then(|x| x.as_str()).map(String::from))
        .filter(|p| !p.is_empty() && dir.join(p).exists());
    Some(last.unwrap_or_else(|| "Default".into()))
}

/// Launches the chosen browser's exe directly with the YouTube login page.
pub fn open_login(saved: &str) -> Result<DefaultBrowser> {
    let Some(b) = pick_browser(saved) else {
        let d = default_browser();
        open::that(LOGIN_URL).map_err(|e| anyhow!("Could not open your browser: {e}"))?;
        return Ok(d);
    };
    let mut cmd = std::process::Command::new(&b.exe);
    if let Some(p) = active_profile(&b.id) {
        cmd.arg(format!("--profile-directory={p}"));
    }
    cmd.arg(LOGIN_URL).spawn().map_err(|e| anyhow!("Could not start {}: {e}", b.name))?;
    tracing::info!("browser sign-in opened in {}", b.name);
    Ok(DefaultBrowser { prog_id: b.id.clone(), name: b.name.clone(), ytdlp: b.ytdlp.clone() })
}

/// Deletes the file when dropped (cookie temp files must never stay on disk).
pub struct TempFile(pub PathBuf);
impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

pub fn temp_cookie_path() -> TempFile {
    let n: u64 = rand::random();
    TempFile(paths::local_root().join(format!("ck-{n:016x}.tmp")))
}

/// Parses a Netscape cookie file into a `k=v; ...` header with only the needed youtube.com cookies.
pub fn filter_netscape(text: &str) -> String {
    let mut out: Vec<(String, String)> = vec![];
    for line in text.lines() {
        let line = line.strip_prefix("#HttpOnly_").unwrap_or(line);
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() < 7 {
            continue;
        }
        let domain = f[0].trim_start_matches('.');
        if domain != "youtube.com" && !domain.ends_with(".youtube.com") {
            continue;
        }
        let (name, value) = (f[5], f[6]);
        if KEEP.contains(&name) && !out.iter().any(|(k, _)| k == name) {
            out.push((name.to_string(), value.to_string()));
        }
    }
    out.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ")
}

/// Netscape cookie file content for yt-dlp from a stored cookie header.
pub fn to_netscape(header: &str) -> String {
    let exp = crate::auth::now() + 30 * 24 * 3600;
    let mut s = String::from("# Netscape HTTP Cookie File\n");
    for part in header.split(';') {
        if let Some((k, v)) = part.trim().split_once('=') {
            s.push_str(&format!(".youtube.com\tTRUE\t/\tTRUE\t{exp}\t{k}\t{v}\n"));
        }
    }
    s
}

/// Imports the youtube.com session from the default browser. Returns the filtered cookie header.
pub async fn import_cookies(saved: &str, proxy: Option<String>) -> Result<String> {
    let b = match pick_browser(saved) {
        Some(x) => DefaultBrowser { prog_id: x.id, name: x.name, ytdlp: x.ytdlp },
        None => default_browser(),
    };
    let Some(name) = b.ytdlp.clone() else {
        return Err(anyhow!("Nava cannot read cookies from {} ({}). Use \"Sign in inside Nava\" instead.", b.name, b.prog_id));
    };
    // Import from the profile the user actually signs in with (e.g. "chrome:Profile 1").
    let spec = match active_profile(&b.prog_id) {
        Some(p) => format!("{name}:{p}"),
        None => name.clone(),
    };
    tracing::info!("importing cookies via yt-dlp from {spec}");
    let tmp = temp_cookie_path();
    let mut cmd = hidden_command("yt-dlp");
    cmd.args(["--no-warnings", "--cookies-from-browser", &spec, "--cookies"]).arg(&tmp.0);
    if let Some(p) = &proxy {
        cmd.args(["--proxy", p]);
    }
    // No URL: yt-dlp loads the browser cookies, writes the jar to --cookies and exits (no network).
    let out = tokio::time::timeout(Duration::from_secs(60), cmd.output())
        .await
        .map_err(|_| anyhow!("Reading browser cookies timed out"))?
        .map_err(|e| anyhow!("yt-dlp not available: {e}"))?;
    let text = std::fs::read_to_string(&tmp.0).unwrap_or_default();
    drop(tmp);
    let header = filter_netscape(&text);
    if header.contains("SAPISID=") {
        tracing::info!("imported YouTube session cookies from {} (values not logged)", b.name);
        return Ok(header);
    }
    let err = String::from_utf8_lossy(&out.stderr).to_lowercase();
    tracing::warn!("browser cookie import from {} failed: {}", b.name, err.lines().last().unwrap_or(""));
    if err.contains("dpapi") || err.contains("app-bound") || err.contains("decrypt") {
        Err(anyhow!("{} locks its cookies with app-bound encryption, so Nava cannot import them. Use \"Sign in inside Nava\" instead (one-time Google sign-in in a Nava window).", b.name))
    } else if err.contains("could not copy") || err.contains("permission denied") || err.contains("being used") {
        if b.prog_id == "chrome" || b.prog_id == "edge" || b.prog_id == "brave" {
            // Chromium keeps the cookie file locked while open, and since v127 encrypts it with
            // app-bound (v20) keys that no outside app can read even when the browser is closed.
            Err(anyhow!("{} locks its cookies (app-bound encryption), so Nava cannot import them. Use \"Sign in inside Nava\" instead (one-time Google sign-in in a Nava window).", b.name))
        } else {
            Err(anyhow!("{} is holding its cookie database. Close {} completely and click Done again, or use \"Sign in inside Nava\".", b.name, b.name))
        }
    } else {
        Err(anyhow!("No YouTube sign-in found in {}. Finish signing in there (music.youtube.com shows your avatar), then click Done.", b.name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_cookie_file() {
        let t = "# Netscape\n.youtube.com\tTRUE\t/\tTRUE\t0\tSAPISID\tabc\n#HttpOnly_.youtube.com\tTRUE\t/\tTRUE\t0\tSID\tx\n.google.com\tTRUE\t/\tTRUE\t0\tSID\ty\n.youtube.com\tTRUE\t/\tTRUE\t0\tYSC\tz\n";
        assert_eq!(filter_netscape(t), "SAPISID=abc; SID=x");
        let n = to_netscape("SAPISID=abc; SID=x");
        assert_eq!(filter_netscape(&n), "SAPISID=abc; SID=x");
    }

    #[test]
    fn maps_prog_ids() {
        assert_eq!(map_prog_id("MSEdgeHTM").1, Some("edge"));
        assert_eq!(map_prog_id("ChromeHTML").1, Some("chrome"));
        assert_eq!(map_prog_id("FirefoxURL-308046B0AF4A39CB").1, Some("firefox"));
    }
}
