//! MCP (Model Context Protocol) server: outside AI apps (Claude Desktop / Claude Code / Cursor...) can use the
//! same music tools as the in-app assistant.
//!
//! Transports:
//! - HTTP: `POST http://127.0.0.1:<port>/mcp` on the loopback server, JSON-RPC 2.0, plain JSON responses
//!   (MCP "streamable HTTP" without SSE). Needs `Authorization: Bearer <token>` (or `?t=<token>`).
//! - stdio: `nava.exe --mcp` reads JSON-RPC lines on stdin and forwards them to the running app (starting
//!   Nava when needed). The port + token are read from `%LOCALAPPDATA%\Nava\mcp.json`, where the token is
//!   DPAPI-protected for this Windows user.
//! See docs/MCP.md.
use std::io::{BufRead, Write};
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use base64::Engine;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::state::AppState;

const PROTOCOL: &str = "2025-06-18";
const SUPPORTED: &[&str] = &["2025-06-18", "2025-03-26", "2024-11-05"];

fn discovery_path() -> std::path::PathBuf {
    crate::paths::local_root().join("mcp.json")
}

/// Writes (or removes) the discovery file the stdio bridge reads.
pub fn write_discovery(port: u16, token: &str, enabled: bool) {
    let path = discovery_path();
    if !enabled {
        let _ = std::fs::remove_file(&path);
        return;
    }
    let protected = match crate::auth::dpapi_protect(token.as_bytes()) {
        Ok(b) => base64::engine::general_purpose::STANDARD.encode(b),
        Err(e) => {
            tracing::warn!("mcp: could not protect the token: {e}");
            return;
        }
    };
    let v = json!({ "port": port, "token": format!("dpapi:{protected}"), "pid": std::process::id(), "version": env!("CARGO_PKG_VERSION") });
    if let Err(e) = std::fs::write(&path, v.to_string()) {
        tracing::warn!("mcp: could not write {}: {e}", path.display());
    }
}

fn read_discovery() -> Option<(u16, String)> {
    let v: Value = serde_json::from_slice(&std::fs::read(discovery_path()).ok()?).ok()?;
    let port = u16::try_from(v.get("port")?.as_u64()?).ok()?;
    let tok = v.get("token")?.as_str()?;
    let raw = base64::engine::general_purpose::STANDARD.decode(tok.strip_prefix("dpapi:")?).ok()?;
    let plain = crate::auth::dpapi_unprotect(&raw).ok()?;
    Some((port, String::from_utf8(plain).ok()?))
}

// ---------------------------------------------------------------- JSON-RPC

fn ok(id: &Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn err(id: &Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn tools_list() -> Value {
    let tools: Vec<Value> = super::tools::defs().iter().map(|t| json!({ "name": t.name, "description": t.description, "inputSchema": t.schema })).collect();
    json!({ "tools": tools })
}

/// Handles one JSON-RPC message. `None` = notification (no response).
pub async fn handle(msg: &Value) -> Option<Value> {
    let id = msg.get("id").cloned();
    let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
    let Some(id) = id else {
        // notifications/initialized, notifications/cancelled...: nothing to answer
        return None;
    };
    let params = msg.get("params").cloned().unwrap_or_else(|| json!({}));
    Some(match method {
        "initialize" => {
            let asked = params.get("protocolVersion").and_then(Value::as_str).unwrap_or(PROTOCOL);
            let ver = if SUPPORTED.contains(&asked) { asked } else { PROTOCOL };
            ok(
                &id,
                json!({
                    "protocolVersion": ver,
                    "capabilities": { "tools": { "listChanged": false } },
                    "serverInfo": { "name": "nava", "title": "Nava music", "version": env!("CARGO_PKG_VERSION") },
                    "instructions": "Nava is a YouTube Music desktop player. Search with search_music, then play_songs / add_to_queue / create_playlist with the returned videoIds. Never invent ids."
                }),
            )
        }
        "ping" => ok(&id, json!({})),
        "tools/list" => ok(&id, tools_list()),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            if !super::tools::defs().iter().any(|t| t.name == name) {
                return Some(err(&id, -32602, &format!("Unknown tool: {name}")));
            }
            let Some(app) = super::app() else { return Some(err(&id, -32603, "Nava is still starting")) };
            let mut fx = super::tools::Effects::default();
            let v = super::tools::call(app, name, &args, &mut fx).await;
            let is_error = v.get("error").is_some();
            ok(&id, json!({ "content": [{ "type": "text", "text": v.to_string() }], "structuredContent": v, "isError": is_error }))
        }
        "resources/list" => ok(&id, json!({ "resources": [] })),
        "prompts/list" => ok(&id, json!({ "prompts": [] })),
        _ => err(&id, -32601, &format!("Method not found: {method}")),
    })
}

// ---------------------------------------------------------------- HTTP endpoint

#[derive(Deserialize)]
pub struct TQuery {
    t: Option<String>,
}

fn authorized(st: &AppState, headers: &HeaderMap, q: &TQuery) -> bool {
    let bearer = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")).map(str::trim);
    bearer == Some(st.token.as_str()) || q.t.as_deref() == Some(st.token.as_str())
}

/// Browsers send Origin: only allow none or loopback (DNS-rebinding guard).
fn origin_ok(headers: &HeaderMap) -> bool {
    match headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) {
        None => true,
        Some(o) => o.starts_with("http://127.0.0.1") || o.starts_with("http://localhost") || o.starts_with("tauri://") || o.starts_with("http://tauri.localhost"),
    }
}

fn json_resp(status: StatusCode, v: &Value) -> Response {
    (status, [(header::CONTENT_TYPE, "application/json")], v.to_string()).into_response()
}

pub async fn http_post(State(st): State<Arc<AppState>>, Query(q): Query<TQuery>, headers: HeaderMap, body: String) -> Response {
    if !st.settings.read().ai.mcp {
        return json_resp(StatusCode::FORBIDDEN, &err(&Value::Null, -32000, "MCP is turned off in Nava Settings > AI assistant"));
    }
    if !origin_ok(&headers) || !authorized(&st, &headers, &q) {
        return json_resp(StatusCode::UNAUTHORIZED, &err(&Value::Null, -32001, "unauthorized"));
    }
    let msg: Value = match serde_json::from_str(&body) {
        Ok(v) => v,
        Err(_) => return json_resp(StatusCode::BAD_REQUEST, &err(&Value::Null, -32700, "Parse error")),
    };
    if let Some(batch) = msg.as_array() {
        let mut out = vec![];
        for m in batch {
            if let Some(r) = handle(m).await {
                out.push(r);
            }
        }
        if out.is_empty() {
            return StatusCode::ACCEPTED.into_response();
        }
        return json_resp(StatusCode::OK, &Value::Array(out));
    }
    match handle(&msg).await {
        Some(r) => json_resp(StatusCode::OK, &r),
        None => StatusCode::ACCEPTED.into_response(),
    }
}

/// GET (SSE stream) is not offered: MCP clients then use plain POST responses.
pub async fn http_get() -> Response {
    (StatusCode::METHOD_NOT_ALLOWED, [(header::ALLOW, "POST")], "").into_response()
}

// ---------------------------------------------------------------- stdio bridge (`nava.exe --mcp`)

fn loopback_client() -> Option<reqwest::Client> {
    reqwest::Client::builder().no_proxy().timeout(Duration::from_secs(120)).build().ok()
}

async fn post(client: &reqwest::Client, port: u16, token: &str, line: &str) -> Result<String, String> {
    let r = client
        .post(format!("http://127.0.0.1:{port}/mcp"))
        .bearer_auth(token)
        .header(header::CONTENT_TYPE, "application/json")
        .body(line.to_string())
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let status = r.status();
    let text = r.text().await.map_err(|e| e.to_string())?;
    if status == reqwest::StatusCode::ACCEPTED {
        return Ok(String::new());
    }
    if text.trim().is_empty() {
        return Err(format!("HTTP {status}"));
    }
    Ok(text)
}

/// Starts Nava (hidden stdio, so it never holds the MCP pipe) and waits for a fresh discovery file.
async fn start_nava(client: &reqwest::Client) -> Option<(u16, String)> {
    let exe = std::env::current_exe().ok()?;
    let _ = std::process::Command::new(exe).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
    for _ in 0..40 {
        tokio::time::sleep(Duration::from_millis(500)).await;
        if let Some((port, tok)) = read_discovery() {
            if post(client, port, &tok, r#"{"jsonrpc":"2.0","id":0,"method":"ping"}"#).await.is_ok() {
                return Some((port, tok));
            }
        }
    }
    None
}

/// Entry for `nava.exe --mcp`. Never writes anything but JSON-RPC to stdout.
pub fn run_stdio_bridge() {
    let rt = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
        Ok(r) => r,
        Err(_) => return,
    };
    rt.block_on(async {
        let Some(client) = loopback_client() else { return };
        let mut conn: Option<(u16, String)> = read_discovery();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
        std::thread::spawn(move || {
            let stdin = std::io::stdin();
            for line in stdin.lock().lines() {
                let Ok(line) = line else { break };
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        let mut started = false;
        while let Some(line) = rx.recv().await {
            let line = line.trim().to_string();
            if line.is_empty() {
                continue;
            }
            let id = serde_json::from_str::<Value>(&line).ok().and_then(|v| v.get("id").cloned());
            let mut reply: Result<String, String> = Err("Nava is not running".into());
            for attempt in 0..2 {
                if let Some((port, tok)) = &conn {
                    reply = post(&client, *port, tok, &line).await;
                    if reply.is_ok() {
                        break;
                    }
                }
                if attempt == 0 {
                    // The app restarted (new port/token) or is closed: reread, then start it once.
                    conn = read_discovery();
                    let alive = match &conn {
                        Some((p, t)) => post(&client, *p, t, r#"{"jsonrpc":"2.0","id":0,"method":"ping"}"#).await.is_ok(),
                        None => false,
                    };
                    if !alive && !started {
                        started = true;
                        conn = start_nava(&client).await;
                    }
                }
            }
            let out = match reply {
                Ok(s) if s.is_empty() => continue,
                Ok(s) => s,
                Err(e) => match id {
                    Some(id) => err(&id, -32000, &format!("Nava is not reachable: {e}. Open Nava and turn on Settings > AI assistant > MCP.")).to_string(),
                    None => continue,
                },
            };
            let mut so = std::io::stdout().lock();
            let _ = so.write_all(out.trim().as_bytes());
            let _ = so.write_all(b"\n");
            let _ = so.flush();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn initialize_and_list() {
        let r = handle(&json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-03-26" } })).await.expect("reply");
        assert_eq!(r["result"]["protocolVersion"], "2025-03-26");
        let r = handle(&json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" })).await.expect("reply");
        assert!(r["result"]["tools"].as_array().is_some_and(|t| t.len() > 10));
        assert!(handle(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).await.is_none());
        let r = handle(&json!({ "jsonrpc": "2.0", "id": 3, "method": "nope" })).await.expect("reply");
        assert_eq!(r["error"]["code"], -32601);
    }
}
