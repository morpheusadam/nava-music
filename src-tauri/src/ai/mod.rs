//! AI music assistant: a provider-neutral chat loop with tool calling.
//!
//! - `Provider` is the only thing an AI backend implements (Gemini today; OpenAI / Claude / local models can be
//!   added later as new files next to `gemini.rs` and one arm in `provider_for`).
//! - `tools` holds the music tools (search, play, queue, playlists, favourites, history, charts...). The same
//!   tools are served to outside AI apps by the MCP endpoint (`mcp.rs`).
//! - Play / queue / transport actions are sent to the WebView as the `ai-action` event; the player lives there.
pub mod gemini;
pub mod mcp;
pub mod tools;

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, OnceLock};

use anyhow::{anyhow, Result};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Manager};

use crate::innertube::Item;
use crate::net::Net;
use crate::state::AppState;

pub type BoxFut<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Max tool rounds per user message (each round = one model call + its tool calls).
const MAX_ROUNDS: usize = 8;
/// Older chat turns beyond this are dropped before sending (keeps requests small and free-tier friendly).
const MAX_HISTORY: usize = 24;

static APP: OnceLock<AppHandle> = OnceLock::new();

/// Called once from `main` setup: tools need the app handle (state + events), also from the MCP server.
pub fn init(app: AppHandle) {
    let _ = APP.set(app);
}

pub fn app() -> Option<&'static AppHandle> {
    APP.get()
}

// ---------------------------------------------------------------- provider-neutral types

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    User,
    Assistant,
    /// Results of the assistant's tool calls.
    Tool,
}

#[derive(Debug, Clone)]
pub struct ToolCall {
    /// Provider call id when it gives one (echoed back with the result).
    pub id: Option<String>,
    pub name: String,
    pub args: Value,
}

#[derive(Debug, Clone)]
pub enum Part {
    Text(String),
    Call(ToolCall),
    Result { id: Option<String>, name: String, value: Value },
}

#[derive(Debug, Clone)]
pub struct Msg {
    pub role: Role,
    pub parts: Vec<Part>,
    /// The provider's own message JSON, replayed unchanged when present (Gemini thought signatures).
    pub raw: Option<Value>,
}

impl Msg {
    pub fn text(role: Role, t: impl Into<String>) -> Self {
        Self { role, parts: vec![Part::Text(t.into())], raw: None }
    }
}

pub struct ToolDef {
    pub name: &'static str,
    pub description: &'static str,
    /// JSON Schema subset understood by Gemini and MCP (type/properties/required/enum/items/description).
    pub schema: Value,
}

/// One model answer: final text, or tool calls to run first.
pub struct Turn {
    pub text: String,
    pub calls: Vec<ToolCall>,
    pub raw: Option<Value>,
    pub model: String,
}

pub struct ChatRequest<'a> {
    pub net: &'a Net,
    pub system: &'a str,
    pub messages: &'a [Msg],
    pub tools: &'a [ToolDef],
    /// Preferred model id ("" = provider default / automatic fallback).
    pub model: &'a str,
}

/// An AI backend. Implementations must never log API keys.
pub trait Provider: Send + Sync {
    fn id(&self) -> &'static str;
    fn chat<'a>(&'a self, req: ChatRequest<'a>) -> BoxFut<'a, Result<Turn>>;
}

/// Providers the UI can offer. Only Gemini is implemented; the others are listed as "coming later".
pub const PROVIDERS: &[(&str, &str, bool)] = &[("gemini", "Google Gemini (free key)", true), ("openai", "OpenAI", false), ("claude", "Anthropic Claude", false), ("local", "Local model (Ollama)", false)];

pub fn provider_for(id: &str, use_dualyrics: bool) -> Result<Box<dyn Provider>> {
    match id {
        "" | "gemini" => Ok(Box::new(gemini::Gemini::new(use_dualyrics))),
        // TODO(later): "openai" | "claude" | "local" => Box::new(openai::OpenAi::new(..)), etc.
        other => Err(anyhow!("The AI provider \"{other}\" is not available yet. Choose Gemini in Settings > AI assistant.")),
    }
}

// ---------------------------------------------------------------- now playing (reported by the WebView)

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NowState {
    pub item: Option<Item>,
    pub playing: bool,
    pub queue_len: usize,
}

static NOW: Mutex<Option<NowState>> = parking_lot::const_mutex(None);

pub fn now() -> NowState {
    NOW.lock().clone().unwrap_or_default()
}

#[tauri::command]
pub fn ai_now(item: Option<Item>, playing: bool, queue_len: Option<usize>) {
    if let Some(i) = &item {
        tools::remember(std::slice::from_ref(i));
    }
    *NOW.lock() = Some(NowState { item, playing, queue_len: queue_len.unwrap_or(0) });
}

// ---------------------------------------------------------------- chat command

#[derive(Debug, Clone, Deserialize)]
pub struct ChatIn {
    /// "user" | "assistant"
    pub role: String,
    pub text: String,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatOut {
    pub text: String,
    /// Songs the assistant found / played (shown as cards under the answer).
    pub tracks: Vec<Item>,
    /// Short labels of what was done ("Playing 20 songs", "Playlist created"...).
    pub actions: Vec<String>,
    pub provider: String,
    pub model: String,
}

fn system_prompt(lang: &str) -> String {
    let now = now();
    let np = match &now.item {
        Some(i) => format!(
            "Now playing: \"{}\" by {} (videoId {}), {}.",
            i.title,
            tools::artists_of(i),
            i.video_id.clone().unwrap_or_default(),
            if now.playing { "playing" } else { "paused" }
        ),
        None => "Nothing is playing.".into(),
    };
    format!(
        "You are the music assistant inside Nava, a YouTube Music desktop app. You can search YouTube Music, play songs, \
         add to the queue, build playlists, read the user's favourites, liked songs, listening history and charts, \
         favourite or dislike songs, and read lyrics.\n\
         Rules:\n\
         - Answer in the user's language (Persian question -> Persian answer, natural and short). The app UI language is \"{lang}\".\n\
         - When the user wants to hear something, act: call play_songs (with a good YouTube Music search query, or with \
           video ids from earlier tool results). For a mood/era/genre request, run 1-3 focused searches and combine the best ids.\n\
         - For a playlist request: gather 15-40 fitting songs with searches, then create_playlist with their ids.\n\
         - Use the user's favourites/history when they say \"my taste\", \"like what I listen to\" or similar.\n\
         - Never invent video ids or playlist ids: use only ids returned by tools.\n\
         - Dislike only when the user clearly asks; it hides the song everywhere.\n\
         - After acting, reply in one or two sentences (what you played or created). No long lists unless asked.\n\
         {np}"
    )
}

#[tauri::command]
pub async fn ai_chat(app: AppHandle, messages: Vec<ChatIn>) -> Result<ChatOut, String> {
    run(&app, messages).await.map_err(|e| e.to_string())
}

pub async fn run(app: &AppHandle, history: Vec<ChatIn>) -> Result<ChatOut> {
    let st = app.state::<Arc<AppState>>().inner().clone();
    let (provider_id, model, lang, use_dl) = {
        let s = st.settings.read();
        (s.ai.provider.clone(), s.ai.model.clone(), s.language.clone(), s.lyrics_use_dualyrics)
    };
    let provider = provider_for(&provider_id, use_dl)?;
    let start = history.len().saturating_sub(MAX_HISTORY);
    let mut msgs: Vec<Msg> = history[start..]
        .iter()
        .filter(|m| !m.text.trim().is_empty())
        .map(|m| Msg::text(if m.role == "assistant" { Role::Assistant } else { Role::User }, m.text.trim()))
        .collect();
    // Providers expect the conversation to start with the user.
    while msgs.first().is_some_and(|m| m.role != Role::User) {
        msgs.remove(0);
    }
    if msgs.is_empty() {
        return Err(anyhow!("Ask something first."));
    }
    let system = system_prompt(&lang);
    let defs = tools::defs();
    let mut fx = tools::Effects::default();
    let mut last_model = String::new();
    for _round in 0..MAX_ROUNDS {
        let turn = provider.chat(ChatRequest { net: &st.net, system: &system, messages: &msgs, tools: defs, model: &model }).await?;
        last_model = turn.model.clone();
        if turn.calls.is_empty() {
            tracing::info!("ai: answered with {} via {} ({} actions)", provider.id(), turn.model, fx.actions.len());
            return Ok(ChatOut { text: turn.text, tracks: fx.tracks, actions: fx.actions, provider: provider.id().into(), model: turn.model });
        }
        let mut parts: Vec<Part> = vec![];
        if !turn.text.trim().is_empty() {
            parts.push(Part::Text(turn.text.clone()));
        }
        parts.extend(turn.calls.iter().cloned().map(Part::Call));
        msgs.push(Msg { role: Role::Assistant, parts, raw: turn.raw });
        let mut results = vec![];
        for c in &turn.calls {
            tracing::info!("ai: tool {}", c.name);
            let value = tools::call(app, &c.name, &c.args, &mut fx).await;
            results.push(Part::Result { id: c.id.clone(), name: c.name.clone(), value });
        }
        msgs.push(Msg { role: Role::Tool, parts: results, raw: None });
    }
    Ok(ChatOut {
        text: "I did several steps but could not finish. Try a simpler request.".into(),
        tracks: fx.tracks,
        actions: fx.actions,
        provider: provider.id().into(),
        model: last_model,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiInfo {
    pub providers: Vec<ProviderInfo>,
    pub models: Vec<String>,
    pub has_keys: bool,
    pub mcp_url: String,
    pub mcp_command: String,
}

#[derive(Serialize)]
pub struct ProviderInfo {
    pub id: String,
    pub name: String,
    pub available: bool,
}

/// What the Settings page and the Assistant view need (no secrets: the MCP token is not included).
#[tauri::command]
pub fn ai_info(app: AppHandle) -> AiInfo {
    let st = app.state::<Arc<AppState>>();
    let use_dl = st.settings.read().lyrics_use_dualyrics;
    AiInfo {
        providers: PROVIDERS.iter().map(|(id, name, ok)| ProviderInfo { id: (*id).into(), name: (*name).into(), available: *ok }).collect(),
        models: crate::translate::MODELS.iter().map(|m| m.to_string()).collect(),
        has_keys: !crate::translate::keys(use_dl).is_empty(),
        mcp_url: format!("{}/mcp", st.loopback_base()),
        mcp_command: std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|_| "nava.exe".into()),
    }
}
