//! Google sign-in.
//! (1) OAuth device-code flow in the default browser; tokens in Windows Credential Manager.
//! (2) Cookie sign-in captured from the in-app WebView; stored DPAPI-encrypted.
use std::sync::{Arc, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{anyhow, Result};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use tauri::{AppHandle, Emitter};

use crate::net::Net;
use crate::paths;
use crate::settings::Settings;

const KR_SERVICE: &str = "Nava";
const KR_TOKENS: &str = "google-oauth-tokens";
const KR_SECRET: &str = "google-oauth-client-secret";
const SCOPE: &str = "https://www.googleapis.com/auth/youtube";

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Tokens {
    access_token: String,
    refresh_token: String,
    expires_at: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthStatus {
    pub signed_in: bool,
    /// oauth | cookies | none
    pub method: String,
    pub has_client: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceCode {
    pub user_code: String,
    pub verification_url: String,
    pub expires_in: u64,
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn kr(name: &str) -> Option<keyring::Entry> {
    keyring::Entry::new(KR_SERVICE, name).ok()
}

pub fn kr_get(name: &str) -> Option<String> {
    kr(name).and_then(|e| e.get_password().ok())
}

pub fn kr_set(name: &str, value: &str) -> Result<()> {
    kr(name).ok_or_else(|| anyhow!("credential store unavailable"))?.set_password(value)?;
    Ok(())
}

pub fn kr_del(name: &str) {
    if let Some(e) = kr(name) {
        let _ = e.delete_credential();
    }
}

// ------------------------------------------------------------------ DPAPI

pub fn dpapi_protect(data: &[u8]) -> Result<Vec<u8>> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB};
    unsafe {
        let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
        let mut out = CRYPT_INTEGER_BLOB::default();
        CryptProtectData(&input, windows::core::PCWSTR::null(), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)?;
        let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        let _ = LocalFree(HLOCAL(out.pbData as *mut core::ffi::c_void));
        Ok(v)
    }
}

pub fn dpapi_unprotect(data: &[u8]) -> Result<Vec<u8>> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB};
    unsafe {
        let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
        let mut out = CRYPT_INTEGER_BLOB::default();
        CryptUnprotectData(&input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)?;
        let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        let _ = LocalFree(HLOCAL(out.pbData as *mut core::ffi::c_void));
        Ok(v)
    }
}

// ------------------------------------------------------------------ Auth

/// Mirror of the stored cookie header for yt-dlp calls (never logged).
static YT_COOKIES: RwLock<Option<String>> = parking_lot::const_rwlock(None);

pub fn ytdlp_cookies() -> Option<String> {
    YT_COOKIES.read().clone()
}

pub struct Auth {
    net: Arc<Net>,
    settings: Arc<RwLock<Settings>>,
    tokens: RwLock<Option<Tokens>>,
    cookies: RwLock<Option<String>>,
    poll_generation: RwLock<u64>,
    app: OnceLock<AppHandle>,
}

impl Auth {
    pub fn new(net: Arc<Net>, settings: Arc<RwLock<Settings>>) -> Self {
        let tokens = kr_get(KR_TOKENS).and_then(|s| serde_json::from_str::<Tokens>(&s).ok());
        let cookies = std::fs::read(paths::cookies_path())
            .ok()
            .and_then(|b| dpapi_unprotect(&b).ok())
            .and_then(|b| String::from_utf8(b).ok())
            .filter(|s| s.contains("SAPISID"));
        *YT_COOKIES.write() = cookies.clone();
        Self {
            net,
            settings,
            tokens: RwLock::new(tokens),
            cookies: RwLock::new(cookies),
            poll_generation: RwLock::new(0),
            app: OnceLock::new(),
        }
    }

    pub fn set_app(&self, app: AppHandle) {
        let _ = self.app.set(app);
    }

    fn changed(&self) {
        if let Some(app) = self.app.get() {
            let _ = app.emit("auth-changed", self.status());
        }
    }

    pub fn status(&self) -> AuthStatus {
        let has_client = !self.settings.read().oauth_client_id.is_empty();
        if self.tokens.read().is_some() {
            AuthStatus { signed_in: true, method: "oauth".into(), has_client }
        } else if self.cookies.read().is_some() {
            AuthStatus { signed_in: true, method: "cookies".into(), has_client }
        } else {
            AuthStatus { signed_in: false, method: "none".into(), has_client }
        }
    }

    pub fn set_client_secret(&self, secret: &str) -> Result<()> {
        if secret.is_empty() {
            kr_del(KR_SECRET);
            Ok(())
        } else {
            kr_set(KR_SECRET, secret)
        }
    }

    pub fn has_client_secret(&self) -> bool {
        kr_get(KR_SECRET).is_some()
    }

    /// Headers that authenticate an InnerTube request (empty when signed out).
    pub async fn headers(&self) -> Vec<(String, String)> {
        if self.tokens.read().is_some() {
            if let Some(tok) = self.access_token().await {
                return vec![
                    ("Authorization".into(), format!("Bearer {tok}")),
                    ("X-Goog-Request-Time".into(), now().to_string()),
                ];
            }
        }
        if let Some(c) = self.cookies.read().clone() {
            if let Some(h) = sapisid_hash(&c, "https://music.youtube.com") {
                return vec![
                    ("Cookie".into(), c),
                    ("Authorization".into(), h),
                    ("X-Goog-AuthUser".into(), "0".into()),
                ];
            }
        }
        vec![]
    }

    async fn access_token(&self) -> Option<String> {
        let t = self.tokens.read().clone()?;
        if t.expires_at > now() + 60 {
            return Some(t.access_token);
        }
        match self.refresh(&t.refresh_token).await {
            Ok(a) => Some(a),
            Err(e) => {
                tracing::warn!("token refresh failed: {e}");
                None
            }
        }
    }

    async fn refresh(&self, refresh_token: &str) -> Result<String> {
        let client_id = self.settings.read().oauth_client_id.clone();
        let secret = kr_get(KR_SECRET).unwrap_or_default();
        let form = [
            ("client_id", client_id.as_str()),
            ("client_secret", secret.as_str()),
            ("refresh_token", refresh_token),
            ("grant_type", "refresh_token"),
        ];
        let r = self
            .net
            .send(|c| c.post("https://oauth2.googleapis.com/token").form(&form).timeout(Duration::from_secs(20)))
            .await?;
        let v: serde_json::Value = r.json().await?;
        let access = v.get("access_token").and_then(|x| x.as_str()).ok_or_else(|| anyhow!("no access_token in refresh response"))?;
        let exp = v.get("expires_in").and_then(|x| x.as_u64()).unwrap_or(3600);
        let t = Tokens { access_token: access.to_string(), refresh_token: refresh_token.to_string(), expires_at: now() + exp };
        let _ = kr_set(KR_TOKENS, &serde_json::to_string(&t)?);
        *self.tokens.write() = Some(t);
        Ok(access.to_string())
    }

    /// Starts the device-code flow; polling continues in the background.
    pub async fn start_device_flow(self: &Arc<Self>) -> Result<DeviceCode> {
        let client_id = self.settings.read().oauth_client_id.clone();
        if client_id.is_empty() {
            return Err(anyhow!("Add your Google OAuth client ID in Settings first."));
        }
        let form = [("client_id", client_id.as_str()), ("scope", SCOPE)];
        let r = self
            .net
            .send(|c| c.post("https://oauth2.googleapis.com/device/code").form(&form).timeout(Duration::from_secs(20)))
            .await?;
        let v: serde_json::Value = r.json().await?;
        if let Some(err) = v.get("error").and_then(|x| x.as_str()) {
            let why = match err {
                "invalid_client" => "the Client ID is not valid. Create an OAuth client of type \"TVs and Limited Input devices\" and paste its ID".to_string(),
                "unauthorized_client" => "this client type cannot use device sign-in. Use the type \"TVs and Limited Input devices\"".to_string(),
                "access_denied" | "org_internal" => "your account is not allowed. Add it as a Test user on the OAuth consent screen".to_string(),
                other => other.to_string(),
            };
            tracing::warn!("device code request rejected: {err}");
            return Err(anyhow!("Google rejected the sign-in request: {why}."));
        }
        let device_code = v.get("device_code").and_then(|x| x.as_str()).ok_or_else(|| anyhow!("no device_code"))?.to_string();
        let code = DeviceCode {
            user_code: v.get("user_code").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            verification_url: v
                .get("verification_url")
                .or_else(|| v.get("verification_uri"))
                .and_then(|x| x.as_str())
                .unwrap_or("https://www.google.com/device")
                .to_string(),
            expires_in: v.get("expires_in").and_then(|x| x.as_u64()).unwrap_or(1800),
        };
        let interval = v.get("interval").and_then(|x| x.as_u64()).unwrap_or(5);
        let gen = {
            let mut g = self.poll_generation.write();
            *g += 1;
            *g
        };
        let me = self.clone();
        let expires = code.expires_in;
        tauri::async_runtime::spawn(async move {
            me.poll_device(device_code, interval, expires, gen).await;
        });
        Ok(code)
    }

    pub fn cancel_device_flow(&self) {
        *self.poll_generation.write() += 1;
    }

    async fn poll_device(&self, device_code: String, mut interval: u64, expires_in: u64, gen: u64) {
        let deadline = now() + expires_in;
        let client_id = self.settings.read().oauth_client_id.clone();
        let secret = kr_get(KR_SECRET).unwrap_or_default();
        while now() < deadline {
            tokio::time::sleep(Duration::from_secs(interval)).await;
            if *self.poll_generation.read() != gen {
                return;
            }
            let form = [
                ("client_id", client_id.as_str()),
                ("client_secret", secret.as_str()),
                ("device_code", device_code.as_str()),
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ];
            let res = self
                .net
                .send(|c| c.post("https://oauth2.googleapis.com/token").form(&form).timeout(Duration::from_secs(20)))
                .await;
            let v: serde_json::Value = match res {
                Ok(r) => r.json().await.unwrap_or_default(),
                Err(e) => {
                    tracing::warn!("device poll error: {e}");
                    continue;
                }
            };
            if let Some(access) = v.get("access_token").and_then(|x| x.as_str()) {
                let t = Tokens {
                    access_token: access.to_string(),
                    refresh_token: v.get("refresh_token").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
                    expires_at: now() + v.get("expires_in").and_then(|x| x.as_u64()).unwrap_or(3600),
                };
                if let Ok(s) = serde_json::to_string(&t) {
                    if let Err(e) = kr_set(KR_TOKENS, &s) {
                        tracing::error!("could not store tokens: {e}");
                    }
                }
                *self.tokens.write() = Some(t);
                tracing::info!("signed in with Google (device flow)");
                self.changed();
                return;
            }
            match v.get("error").and_then(|x| x.as_str()) {
                Some("authorization_pending") => {}
                Some("slow_down") => interval += 5,
                Some(other) => {
                    tracing::warn!("device flow ended: {other}");
                    if let Some(app) = self.app.get() {
                        let _ = app.emit("auth-error", format!("Sign-in failed: {other}"));
                    }
                    return;
                }
                None => {}
            }
        }
    }

    /// Stores captured youtube.com cookies (DPAPI-encrypted on disk).
    pub fn set_cookies(&self, cookie_header: String) -> Result<()> {
        if !cookie_header.contains("SAPISID") {
            return Err(anyhow!("Not signed in yet (no SAPISID cookie)."));
        }
        let enc = dpapi_protect(cookie_header.as_bytes())?;
        std::fs::write(paths::cookies_path(), enc)?;
        *YT_COOKIES.write() = Some(cookie_header.clone());
        *self.cookies.write() = Some(cookie_header);
        tracing::info!("signed in with YouTube session cookies");
        self.changed();
        Ok(())
    }

    pub fn sign_out(&self) {
        self.cancel_device_flow();
        kr_del(KR_TOKENS);
        let _ = std::fs::remove_file(paths::cookies_path());
        *self.tokens.write() = None;
        *self.cookies.write() = None;
        *YT_COOKIES.write() = None;
        self.changed();
    }
}

/// `SAPISIDHASH <ts>_<sha1(ts SAPISID origin)>` from a cookie header.
pub fn sapisid_hash(cookies: &str, origin: &str) -> Option<String> {
    let mut sapisid = None;
    for part in cookies.split(';') {
        let Some((k, v)) = part.trim().split_once('=') else { continue };
        if k == "SAPISID" || (k == "__Secure-3PAPISID" && sapisid.is_none()) {
            sapisid = Some(v.to_string());
        }
    }
    let sapisid = sapisid?;
    let ts = now();
    let mut h = Sha1::new();
    h.update(format!("{ts} {sapisid} {origin}"));
    Some(format!("SAPISIDHASH {ts}_{}", hex::encode(h.finalize())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sapisid() {
        let h = sapisid_hash("A=1; SAPISID=abc; B=2", "https://music.youtube.com").expect("hash");
        assert!(h.starts_with("SAPISIDHASH "));
        assert!(sapisid_hash("A=1", "x").is_none());
    }

    #[test]
    fn dpapi_roundtrip() {
        let e = dpapi_protect(b"hello").expect("protect");
        assert_eq!(dpapi_unprotect(&e).expect("unprotect"), b"hello");
    }
}
