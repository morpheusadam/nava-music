//! Gemini provider (function calling) using the user's own free keys from translate.rs
//! (Credential Manager, optionally Dualyrics' keys) with the same model x key cooldowns.
use std::time::Duration;

use anyhow::{anyhow, Result};
use serde_json::{json, Value};

use super::{BoxFut, ChatRequest, Msg, Part, Provider, Role, ToolCall, ToolDef, Turn};
use crate::translate::{cooldown, cooling, keys, mask, rate_limit_wait, GEMINI_URL, MODELS};

pub struct Gemini {
    use_dualyrics: bool,
}

impl Gemini {
    pub fn new(use_dualyrics: bool) -> Self {
        Self { use_dualyrics }
    }
}

impl Provider for Gemini {
    fn id(&self) -> &'static str {
        "gemini"
    }

    fn chat<'a>(&'a self, req: ChatRequest<'a>) -> BoxFut<'a, Result<Turn>> {
        Box::pin(async move {
            let keys = keys(self.use_dualyrics);
            if keys.is_empty() {
                return Err(anyhow!("No Gemini key yet. Add your free key (aistudio.google.com/apikey) in Settings > Lyrics."));
            }
            let models: Vec<String> = if req.model.is_empty() {
                MODELS.iter().map(|m| m.to_string()).collect()
            } else {
                std::iter::once(req.model.to_string()).chain(MODELS.iter().filter(|m| **m != req.model).map(|m| m.to_string())).collect()
            };
            let body = request_body(req.system, req.messages, req.tools);
            let mut errors: Vec<String> = vec![];
            for model in &models {
                for key in &keys {
                    if cooling(model, key) {
                        continue;
                    }
                    match once(req.net, model, key, &body).await {
                        Ok(t) => return Ok(t),
                        Err(e) => errors.push(e.to_string()),
                    }
                }
            }
            if errors.is_empty() {
                return Err(anyhow!("All Gemini keys are resting after rate limits. Try again in a minute."));
            }
            tracing::warn!("ai gemini failed: {}", errors.join(" | "));
            Err(anyhow!("Gemini did not answer: {}", errors.last().cloned().unwrap_or_default()))
        })
    }
}

/// Gemini wants a plain OpenAPI-style schema: drop keys it rejects.
fn clean_schema(v: &Value) -> Value {
    match v {
        Value::Object(o) => {
            let mut out = serde_json::Map::new();
            for (k, x) in o {
                if matches!(k.as_str(), "additionalProperties" | "$schema" | "default" | "minimum" | "maximum") {
                    continue;
                }
                out.insert(k.clone(), clean_schema(x));
            }
            Value::Object(out)
        }
        Value::Array(a) => Value::Array(a.iter().map(clean_schema).collect()),
        x => x.clone(),
    }
}

pub fn request_body(system: &str, messages: &[Msg], tools: &[ToolDef]) -> Value {
    let contents: Vec<Value> = messages.iter().map(content_of).collect();
    let decls: Vec<Value> = tools
        .iter()
        .map(|t| {
            let mut d = json!({ "name": t.name, "description": t.description });
            let props_empty = t.schema.get("properties").and_then(Value::as_object).map_or(true, |p| p.is_empty());
            if !props_empty {
                d["parameters"] = clean_schema(&t.schema);
            }
            d
        })
        .collect();
    let safety: Vec<Value> = ["HARM_CATEGORY_HARASSMENT", "HARM_CATEGORY_HATE_SPEECH", "HARM_CATEGORY_SEXUALLY_EXPLICIT", "HARM_CATEGORY_DANGEROUS_CONTENT"]
        .iter()
        .map(|c| json!({ "category": c, "threshold": "BLOCK_ONLY_HIGH" }))
        .collect();
    json!({
        "systemInstruction": { "parts": [{ "text": system }] },
        "contents": contents,
        "tools": [{ "functionDeclarations": decls }],
        "toolConfig": { "functionCallingConfig": { "mode": "AUTO" } },
        "generationConfig": { "temperature": 0.6 },
        "safetySettings": safety,
    })
}

fn content_of(m: &Msg) -> Value {
    if let Some(raw) = &m.raw {
        return raw.clone();
    }
    let parts: Vec<Value> = m
        .parts
        .iter()
        .map(|p| match p {
            Part::Text(t) => json!({ "text": t }),
            Part::Call(c) => {
                let mut fc = json!({ "name": c.name, "args": c.args });
                if let Some(id) = &c.id {
                    fc["id"] = json!(id);
                }
                json!({ "functionCall": fc })
            }
            Part::Result { id, name, value } => {
                // functionResponse.response must be an object.
                let response = if value.is_object() { value.clone() } else { json!({ "result": value }) };
                let mut fr = json!({ "name": name, "response": response });
                if let Some(id) = id {
                    fr["id"] = json!(id);
                }
                json!({ "functionResponse": fr })
            }
        })
        .collect();
    let role = match m.role {
        Role::Assistant => "model",
        Role::User | Role::Tool => "user",
    };
    json!({ "role": role, "parts": parts })
}

async fn once(net: &crate::net::Net, model: &str, key: &str, body: &Value) -> Result<Turn> {
    let url = GEMINI_URL.replace("{model}", model);
    let r = net
        .send(|c| c.post(&url).header("x-goog-api-key", key).json(body).timeout(Duration::from_secs(60)))
        .await
        .map_err(|e| anyhow!("{model}: network: {e}"))?;
    let status = r.status().as_u16();
    if !r.status().is_success() {
        let raw: String = r.text().await.unwrap_or_default().chars().take(4000).collect();
        let msg = serde_json::from_str::<Value>(&raw).ok().and_then(|v| v.pointer("/error/message").and_then(Value::as_str).map(String::from)).unwrap_or_default();
        let msg: String = msg.chars().take(160).collect();
        match status {
            429 => cooldown(model, key, rate_limit_wait(&msg, &raw)),
            401 | 403 => cooldown(model, key, 3600.0),
            404 => cooldown(model, key, 24.0 * 3600.0),
            400 => {} // usually our request (schema / history): the next model may accept it
            _ => cooldown(model, key, 30.0),
        }
        return Err(anyhow!("{model} key {}: HTTP {status} {msg}", mask(key)));
    }
    let j: Value = r.json().await.map_err(|e| anyhow!("{model}: bad JSON: {e}"))?;
    parse_turn(&j, model)
}

pub fn parse_turn(j: &Value, model: &str) -> Result<Turn> {
    let content = j.pointer("/candidates/0/content").cloned();
    let Some(content) = content else {
        let why = j.pointer("/promptFeedback/blockReason").and_then(Value::as_str).or_else(|| j.pointer("/candidates/0/finishReason").and_then(Value::as_str)).unwrap_or("empty answer");
        return Err(anyhow!("{model}: {why}"));
    };
    let parts = content.get("parts").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut text = String::new();
    let mut calls = vec![];
    for p in &parts {
        if p.get("thought").and_then(Value::as_bool).unwrap_or(false) {
            continue;
        }
        if let Some(t) = p.get("text").and_then(Value::as_str) {
            text.push_str(t);
        }
        if let Some(fc) = p.get("functionCall") {
            let name = fc.get("name").and_then(Value::as_str).unwrap_or("").to_string();
            if name.is_empty() {
                continue;
            }
            calls.push(ToolCall { id: fc.get("id").and_then(Value::as_str).map(String::from), name, args: fc.get("args").cloned().unwrap_or_else(|| json!({})) });
        }
    }
    if text.trim().is_empty() && calls.is_empty() {
        let why = j.pointer("/candidates/0/finishReason").and_then(Value::as_str).unwrap_or("empty answer");
        return Err(anyhow!("{model}: {why}"));
    }
    // Keep the model's own content (with thought signatures) for the next round.
    let mut raw = content;
    if raw.get("role").is_none() {
        raw["role"] = json!("model");
    }
    Ok(Turn { text: text.trim().to_string(), calls, raw: Some(raw), model: model.to_string() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_calls_and_text() {
        let j = json!({ "candidates": [{ "content": { "role": "model", "parts": [
            { "text": "ok" },
            { "functionCall": { "name": "play_songs", "args": { "query": "sad persian" } }, "thoughtSignature": "abc" }
        ] } }] });
        let t = parse_turn(&j, "m").expect("turn");
        assert_eq!(t.text, "ok");
        assert_eq!(t.calls.len(), 1);
        assert_eq!(t.calls[0].name, "play_songs");
        assert_eq!(t.raw.as_ref().and_then(|r| r.pointer("/parts/1/thoughtSignature")).and_then(Value::as_str), Some("abc"));
    }

    #[test]
    fn blocked_answer_is_error() {
        let j = json!({ "promptFeedback": { "blockReason": "SAFETY" } });
        assert!(parse_turn(&j, "m").is_err());
    }

    #[test]
    fn tool_results_become_function_responses() {
        let m = Msg { role: Role::Tool, parts: vec![Part::Result { id: None, name: "now_playing".into(), value: json!([1, 2]) }], raw: None };
        let c = content_of(&m);
        assert_eq!(c["role"], "user");
        assert_eq!(c.pointer("/parts/0/functionResponse/response/result/1"), Some(&json!(2)));
    }
}
