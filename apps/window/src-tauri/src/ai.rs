//! AI matching for photos, kept cheap: photos are grouped on this PC first (taken
//! or downloaded within a few hours of each other), then Claude sees only 4 small
//! thumbnails per group plus the names of your photo folders, and answers which
//! folder the group belongs in. Answers are cached, so a group is never sent twice.
//! Without a key nothing is sent and the rule-based suggestions still work.

use crate::state::AppState;
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tauri::State;

const GAP_MS: i64 = 3 * 3_600_000;
const MIN_GROUP: usize = 5;
const MAX_CALLS_PER_RUN: usize = 6;

#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Settings {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub model: String,
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default)]
    pub calls: u64,
    #[serde(default)]
    pub input_tokens: u64,
    #[serde(default)]
    pub output_tokens: u64,
}
fn yes() -> bool {
    true
}

#[derive(Serialize)]
pub struct SettingsView {
    pub has_key: bool,
    pub key_hint: String,
    pub model: String,
    pub enabled: bool,
    pub calls: u64,
    pub input_tokens: u64,
    pub output_tokens: u64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Answer {
    /// Existing folder path, or None for a new folder.
    pub folder: Option<String>,
    pub new_name: String,
    pub label: String,
    pub confidence: f64,
}

pub struct Photo {
    pub path: String,
    pub at: i64,
    pub size: u64,
}

pub struct Group {
    pub key: String,
    pub photos: Vec<Photo>,
    pub answer: Answer,
}

fn file(state: &AppState, n: &str) -> PathBuf {
    state.db_path.with_file_name(n)
}

pub fn settings(state: &AppState) -> Settings {
    let saved = std::fs::read(file(state, "ai.json")).ok().and_then(|b| serde_json::from_slice::<Settings>(&b).ok());
    let chosen = saved.is_some();
    let mut s: Settings = saved.unwrap_or(Settings { enabled: true, ..Default::default() });
    if s.model.is_empty() {
        s.model = "claude-opus-5-5".into();
    }
    // A key in the environment is only used once the person has turned AI on in Settings:
    // photos are never sent anywhere just because some other tool set that variable.
    if s.key.is_empty() && chosen {
        if let Ok(k) = std::env::var("ANTHROPIC_API_KEY") {
            s.key = k;
        }
    }
    s
}

fn save(state: &AppState, s: &Settings) {
    if let Ok(b) = serde_json::to_vec_pretty(s) {
        let _ = std::fs::write(file(state, "ai.json"), b);
    }
}

#[tauri::command]
pub async fn ai_settings(state: State<'_, AppState>) -> Result<SettingsView, String> {
    let s = settings(&state);
    Ok(SettingsView {
        has_key: !s.key.is_empty(),
        key_hint: if s.key.chars().count() > 8 { format!("…{}", s.key.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect::<String>()) } else { String::new() },
        model: s.model,
        enabled: s.enabled,
        calls: s.calls,
        input_tokens: s.input_tokens,
        output_tokens: s.output_tokens,
    })
}

#[tauri::command]
pub async fn set_ai_settings(state: State<'_, AppState>, key: Option<String>, model: Option<String>, enabled: Option<bool>) -> Result<(), String> {
    let mut s: Settings = std::fs::read(file(&state, "ai.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Settings { enabled: true, ..Default::default() });
    if let Some(k) = key {
        s.key = k.trim().to_string();
    }
    if let Some(m) = model {
        s.model = m;
    }
    if let Some(e) = enabled {
        s.enabled = e;
    }
    save(&state, &s);
    Ok(())
}

fn load_cache(state: &AppState) -> HashMap<String, Answer> {
    std::fs::read(file(state, "ai-cache.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// Split photos into groups by time: a gap of more than 3 hours starts a new group.
fn cluster(mut photos: Vec<Photo>) -> Vec<Vec<Photo>> {
    photos.sort_by_key(|p| p.at);
    let mut out: Vec<Vec<Photo>> = vec![];
    for p in photos {
        match out.last_mut() {
            Some(g) if p.at - g.last().map(|x| x.at).unwrap_or(0) < GAP_MS => g.push(p),
            _ => out.push(vec![p]),
        }
    }
    out.into_iter().filter(|g| g.len() >= MIN_GROUP).collect()
}

/// A group keeps its key as it grows: the day and the first photo's name.
fn key_of(g: &[Photo]) -> String {
    let first = &g[0];
    let day = first.at / 86_400_000;
    format!("{day}:{}", Path::new(&first.path).file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default())
}

fn ask(s: &Settings, thumbs: &[Vec<u8>], count: usize, date: &str, folders: &[(String, String)]) -> Result<(Answer, u64, u64), String> {
    let list = folders.iter().enumerate().map(|(i, f)| format!("{i}. {}", f.1)).collect::<Vec<_>>().join("\n");
    let mut content: Vec<Value> = thumbs
        .iter()
        .map(|png| json!({"type": "image", "source": {"type": "base64", "media_type": "image/png", "data": base64::engine::general_purpose::STANDARD.encode(png)}}))
        .collect();
    content.push(json!({"type": "text", "text": format!(
        "These {} photos are a sample from a group of {count} photos taken or downloaded around {date} on someone's PC. \
         They are loose in Downloads, Desktop or Pictures.\n\nThe person's existing photo folders:\n{list}\n\n\
         Which folder does this group belong in? Pick an index only if the photos clearly fit that folder's subject \
         (same event, trip, person or topic); otherwise use -1 and suggest a short new folder name in the person's style \
         (for example \"Goa trip 2026\"). `label` is 2-5 words describing the group, like \"wedding photos\" or \"receipts and bills\". \
         `confidence` is 0 to 1.", thumbs.len())}));
    let body = json!({
        "model": s.model,
        "max_tokens": 1024,
        "output_config": {
            "effort": "low",
            "format": {"type": "json_schema", "schema": {
                "type": "object",
                "properties": {
                    "folder_index": {"type": "integer"},
                    "new_name": {"type": "string"},
                    "label": {"type": "string"},
                    "confidence": {"type": "number"}
                },
                "required": ["folder_index", "new_name", "label", "confidence"],
                "additionalProperties": false
            }}
        },
        "messages": [{"role": "user", "content": content}]
    });
    let mut resp = ureq::post("https://api.anthropic.com/v1/messages")
        .header("x-api-key", &s.key)
        .header("anthropic-version", "2026-10-21")
        .header("content-type", "application/json")
        .config()
        .http_status_as_error(false)
        // A stuck connection must not hold Organize forever.
        .timeout_global(Some(std::time::Duration::from_secs(60)))
        .build()
        .send_json(&body)
        .map_err(|e| format!("Couldn't reach Claude: {e}"))?;
    let status = resp.status().as_u16();
    let v: Value = resp.body_mut().read_json().map_err(|e| e.to_string())?;
    if status != 200 {
        let msg = v["error"]["message"].as_str().unwrap_or("unknown error");
        return Err(match status {
            401 => "Your Claude API key was refused. Check it in Settings.".into(),
            429 => "Claude is busy right now (rate limit). Ferret will try again later.".into(),
            _ => format!("Claude answered {status}: {msg}"),
        });
    }
    if v["stop_reason"] == "refusal" {
        return Err("Claude declined this group.".into());
    }
    let text = v["content"].as_array().into_iter().flatten().filter(|b| b["type"] == "text").filter_map(|b| b["text"].as_str()).collect::<String>();
    let a: Value = serde_json::from_str(text.trim()).map_err(|_| "Claude's answer wasn't readable.".to_string())?;
    let idx = a["folder_index"].as_i64().unwrap_or(-1);
    let folder = (idx >= 0).then(|| folders.get(idx as usize).map(|f| f.0.clone())).flatten();
    Ok((
        Answer {
            folder,
            new_name: a["new_name"].as_str().unwrap_or("").trim().to_string(),
            label: a["label"].as_str().unwrap_or("these photos").trim().to_string(),
            confidence: a["confidence"].as_f64().unwrap_or(0.0),
        },
        v["usage"]["input_tokens"].as_u64().unwrap_or(0),
        v["usage"]["output_tokens"].as_u64().unwrap_or(0),
    ))
}

/// Group loose photos and get (cached or fresh) answers for them.
/// `folders` are (path, display name) of folders that already hold photos.
pub fn match_photos(state: &AppState, photos: Vec<Photo>, folders: Vec<(String, String)>) -> (Vec<Group>, Option<String>) {
    let mut s = settings(state);
    let groups = cluster(photos);
    if groups.is_empty() {
        return (vec![], None);
    }
    let mut cache = load_cache(state);
    let mut calls = 0;
    let mut error = None;
    let mut out = vec![];
    for g in groups {
        let key = key_of(&g);
        if !cache.contains_key(&key) {
            if s.key.is_empty() || !s.enabled || calls >= MAX_CALLS_PER_RUN || error.is_some() {
                continue;
            }
            // 4 thumbnails spread over the group.
            let step = (g.len() / 4).max(1);
            let thumbs: Vec<Vec<u8>> = g.iter().step_by(step).take(4).filter_map(|p| crate::thumbs::png(&p.path, 256).ok()).collect();
            if thumbs.is_empty() {
                continue;
            }
            let date = chrono::DateTime::from_timestamp_millis(g[0].at).map(|d| d.format("%-d %B %Y").to_string()).unwrap_or_default();
            calls += 1;
            match ask(&s, &thumbs, g.len(), &date, &folders) {
                Ok((a, i, o)) => {
                    s.calls += 1;
                    s.input_tokens += i;
                    s.output_tokens += o;
                    cache.insert(key.clone(), a);
                }
                Err(e) => error = Some(e),
            }
        }
        if let Some(a) = cache.get(&key) {
            out.push(Group { key, photos: g, answer: a.clone() });
        }
    }
    if calls > 0 {
        save(state, &s);
        if let Ok(b) = serde_json::to_vec(&cache) {
            let _ = std::fs::write(file(state, "ai-cache.json"), b);
        }
    }
    (out, error)
}
