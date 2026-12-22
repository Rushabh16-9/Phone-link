// SPDX-License-Identifier: GPL-3.0-or-later
//! On-device AI "Catch Me Up" & Smart Reply helper.
//!
//! Strictly local: communicates only with `127.0.0.1:11434` (local Ollama)
//! and falls back to deterministic local heuristics when Ollama is unavailable.

use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
    time::Duration,
};

use serde_json::{Value, json};

const OLLAMA_ADDR: ([u8; 4], u16) = ([127, 0, 0, 1], 11434);
const CONNECT_TIMEOUT: Duration = Duration::from_millis(800);
const IO_TIMEOUT: Duration = Duration::from_secs(12);

/// Compact notification item for local summarization.
#[derive(Debug, Clone)]
pub struct DigestItem {
    pub app: String,
    pub title: String,
    pub text: String,
}

/// Summarizes missed notifications using local Ollama (`127.0.0.1:11434`),
/// falling back to a structured local grouping summary if Ollama is offline.
pub fn catch_me_up(items: &[DigestItem], model: Option<&str>) -> String {
    if items.is_empty() {
        return "You're all caught up — no unread notifications.".to_owned();
    }
    let prompt = build_digest_prompt(items);
    if let Ok(summary) = query_local_ollama(&prompt, model.unwrap_or("llama3.2"))
        && !summary.trim().is_empty()
    {
        return summary.trim().to_owned();
    }
    fallback_digest(items)
}

/// Generates 3 short quick-reply suggestions locally.
pub fn suggest_replies(sender: &str, message: &str) -> Vec<String> {
    let lower = message.trim().to_lowercase();
    if lower.contains("where are you") || lower.contains("eta") || lower.contains("omw") {
        return vec![
            "On my way!".into(),
            "Give me 10 minutes.".into(),
            "Leaving now, see you soon.".into(),
        ];
    }
    if lower.contains("call") || lower.contains("free") || lower.contains("talk") {
        return vec![
            "Free in 10 mins — I'll call you.".into(),
            "In a meeting right now, text me?".into(),
            "Sure, call me now.".into(),
        ];
    }
    if lower.ends_with('?') {
        return vec![
            "Yes, sounds good!".into(),
            "Let me check and get back to you.".into(),
            "Not right now, maybe later.".into(),
        ];
    }
    let _ = sender;
    vec!["Got it, thanks!".into(), "Sounds good 👍".into(), "I'll check shortly.".into()]
}

fn build_digest_prompt(items: &[DigestItem]) -> String {
    let mut out = String::from(
        "Summarize these recent phone/PC notifications into 3-5 concise bullet points by priority. Never invent details:\n",
    );
    for (idx, item) in items.iter().take(25).enumerate() {
        out.push_str(&format!("{}. [{}] {}: {}\n", idx + 1, item.app, item.title, item.text));
    }
    out
}

fn fallback_digest(items: &[DigestItem]) -> String {
    let mut by_app: std::collections::BTreeMap<&str, Vec<&DigestItem>> = std::collections::BTreeMap::new();
    for item in items {
        by_app.entry(item.app.as_str()).or_default().push(item);
    }
    let mut lines = vec![format!("Catch-up ({} notifications across {} apps):", items.len(), by_app.len())];
    for (app, group) in by_app {
        let latest = group.first().map(|i| i.title.as_str()).unwrap_or("");
        lines.push(format!("• {app} ({}): {latest}", group.len()));
    }
    lines.join("\n")
}

fn query_local_ollama(prompt: &str, model: &str) -> Result<String, String> {
    let addr = SocketAddr::from(OLLAMA_ADDR);
    let mut stream = TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT).map_err(|e| e.to_string())?;
    let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
    let _ = stream.set_write_timeout(Some(IO_TIMEOUT));

    let body = serde_json::to_vec(&json!({
        "model": model,
        "prompt": prompt,
        "stream": false,
    }))
    .map_err(|e| e.to_string())?;

    let req = format!(
        "POST /api/generate HTTP/1.1\r\nHost: 127.0.0.1:11434\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    stream.write_all(&body).map_err(|e| e.to_string())?;

    let mut raw = Vec::new();
    stream.take(512 * 1024).read_to_end(&mut raw).map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&raw);
    let (_, json_part) = text.split_once("\r\n\r\n").ok_or("bad HTTP response")?;
    let parsed: Value = serde_json::from_str(json_part).map_err(|e| e.to_string())?;
    parsed["response"].as_str().map(str::to_owned).ok_or_else(|| "missing response".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_digest_groups_by_app() {
        let items = vec![
            DigestItem { app: "WhatsApp".into(), title: "Alex".into(), text: "Lunch?".into() },
            DigestItem { app: "WhatsApp".into(), title: "Sam".into(), text: "On my way".into() },
            DigestItem { app: "Gmail".into(), title: "Invoice".into(), text: "Attached".into() },
        ];
        let digest = fallback_digest(&items);
        assert!(digest.contains("3 notifications across 2 apps"));
        assert!(digest.contains("WhatsApp (2): Alex"));
        assert!(digest.contains("Gmail (1): Invoice"));
    }

    #[test]
    fn smart_replies_adapt_to_context() {
        let eta = suggest_replies("Alex", "Where are you?");
        assert!(eta.iter().any(|r| r.contains("On my way")));
        let call = suggest_replies("Boss", "Can we call now?");
        assert!(call.iter().any(|r| r.contains("meeting")));
    }
}
