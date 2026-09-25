use serde_json::Value;

use crate::domain::ports::{ImportedConversation, ImportedMessage, ImportedSourceContext};
use crate::error::AppResult;

use super::db::{
    list_messages_for_session, list_parts_for_message, OpenCodeMessageRecord, OpenCodePartRecord,
    OpenCodeSessionRecord,
};

pub fn session_to_conversation(
    conn: &rusqlite::Connection,
    session: &OpenCodeSessionRecord,
) -> AppResult<Option<ImportedConversation>> {
    let message_rows = list_messages_for_session(conn, &session.id)?;
    let mut messages = Vec::new();

    for message_row in &message_rows {
        let parts = list_parts_for_message(conn, &message_row.id)?;
        if let Some(message) = message_to_imported(message_row, &parts) {
            messages.push(message);
        }
    }

    if messages.is_empty() {
        return Ok(None);
    }

    let model = session_model(session).or_else(|| {
        messages.iter().rev().find_map(|message| {
            serde_json::from_str::<Value>(&message.raw_json)
                .ok()
                .and_then(|data| message_model_from_data(&data))
        })
    });

    Ok(Some(ImportedConversation {
        id: session.id.clone(),
        title: fallback_title(session),
        create_time: Some(ms_to_seconds(session.time_created)),
        update_time: Some(ms_to_seconds(session.time_updated)),
        model,
        messages,
        source_contexts: source_contexts_for_session(session),
    }))
}

fn message_to_imported(
    message: &OpenCodeMessageRecord,
    parts: &[OpenCodePartRecord],
) -> Option<ImportedMessage> {
    let role = message
        .data
        .get("role")
        .and_then(|value| value.as_str())
        .map(normalize_role)
        .unwrap_or("assistant");

    // Skip pure error-only assistant shells with no useful parts.
    let content = render_parts(parts);
    if content.trim().is_empty() {
        // Keep user/assistant errors visible if message carries an error payload.
        if let Some(error_text) = extract_error_text(&message.data) {
            return Some(ImportedMessage {
                id: message.id.clone(),
                role: role.to_string(),
                content: error_text,
                create_time: Some(ms_to_seconds(message.time_created)),
                raw_json: serde_json::to_string(&message.data).unwrap_or_else(|_| "{}".to_string()),
                attachments: Vec::new(),
            });
        }
        return None;
    }

    Some(ImportedMessage {
        id: message.id.clone(),
        role: role.to_string(),
        content,
        create_time: Some(ms_to_seconds(message.time_created)),
        raw_json: serde_json::to_string(&message.data).unwrap_or_else(|_| "{}".to_string()),
        attachments: Vec::new(),
    })
}

fn render_parts(parts: &[OpenCodePartRecord]) -> String {
    let mut blocks = Vec::new();

    for part in parts {
        let part_type = part
            .data
            .get("type")
            .and_then(|value| value.as_str())
            .unwrap_or("");

        match part_type {
            "text" => {
                if let Some(text) = part.data.get("text").and_then(|value| value.as_str()) {
                    let trimmed = text.trim();
                    if !trimmed.is_empty() {
                        blocks.push(trimmed.to_string());
                    }
                }
            }
            "reasoning" => {
                if let Some(text) = part.data.get("text").and_then(|value| value.as_str()) {
                    let trimmed = text.trim();
                    if !trimmed.is_empty() {
                        blocks.push(format!("_Thinking:_\n{trimmed}"));
                    }
                }
            }
            "tool" => {
                if let Some(block) = render_tool_part(&part.data) {
                    blocks.push(block);
                }
            }
            "file" => {
                let name = part
                    .data
                    .get("filename")
                    .and_then(|value| value.as_str())
                    .or_else(|| {
                        part.data
                            .get("source")
                            .and_then(|source| source.get("path"))
                            .and_then(|value| value.as_str())
                    })
                    .unwrap_or("file");
                blocks.push(format!("📎 `{name}`"));
            }
            "subtask" => {
                let description = part
                    .data
                    .get("description")
                    .and_then(|value| value.as_str())
                    .unwrap_or("subtask");
                let prompt = part
                    .data
                    .get("prompt")
                    .and_then(|value| value.as_str())
                    .unwrap_or("")
                    .trim();
                if prompt.is_empty() {
                    blocks.push(format!("**Subtask:** {description}"));
                } else {
                    let excerpt = truncate(prompt, 800);
                    blocks.push(format!("**Subtask:** {description}\n\n{excerpt}"));
                }
            }
            "step-start" | "step-finish" => {}
            _ => {}
        }
    }

    blocks.join("\n\n")
}

fn render_tool_part(data: &Value) -> Option<String> {
    let tool = data.get("tool").and_then(|value| value.as_str()).unwrap_or("tool");
    let state = data.get("state")?;
    let status = state
        .get("status")
        .and_then(|value| value.as_str())
        .unwrap_or("");
    let title = state
        .get("title")
        .and_then(|value| value.as_str())
        .unwrap_or("");

    let mut lines = Vec::new();
    if title.is_empty() {
        lines.push(format!("**Tool `{tool}`** ({status})"));
    } else {
        lines.push(format!("**Tool `{tool}`** — {title} ({status})"));
    }

    if let Some(input) = state.get("input") {
        let rendered = compact_json(input, 400);
        if !rendered.is_empty() {
            lines.push(format!("Input: `{rendered}`"));
        }
    }

    if let Some(output) = state.get("output").and_then(|value| value.as_str()) {
        let trimmed = output.trim();
        if !trimmed.is_empty() {
            lines.push(format!("```\n{}\n```", truncate(trimmed, 2000)));
        }
    }

    Some(lines.join("\n"))
}

fn extract_error_text(data: &Value) -> Option<String> {
    let error = data.get("error")?;
    let name = error
        .get("name")
        .and_then(|value| value.as_str())
        .unwrap_or("Error");
    let message = error
        .get("data")
        .and_then(|data| data.get("message"))
        .and_then(|value| value.as_str())
        .or_else(|| error.get("message").and_then(|value| value.as_str()))
        .unwrap_or("");
    if message.is_empty() {
        Some(format!("⚠️ {name}"))
    } else {
        Some(format!("⚠️ {name}: {message}"))
    }
}

fn session_model(session: &OpenCodeSessionRecord) -> Option<String> {
    let raw = session.model.as_deref()?;
    if let Ok(value) = serde_json::from_str::<Value>(raw) {
        return message_model_from_data(&value).or_else(|| {
            let id = value.get("id").and_then(|v| v.as_str())?;
            let provider = value
                .get("providerID")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if provider.is_empty() {
                Some(id.to_string())
            } else {
                Some(format!("{provider}/{id}"))
            }
        });
    }
    let trimmed = raw.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

fn message_model_from_data(data: &Value) -> Option<String> {
    if let Some(model_id) = data.get("modelID").and_then(|value| value.as_str()) {
        let provider = data
            .get("providerID")
            .and_then(|value| value.as_str())
            .unwrap_or("");
        return Some(if provider.is_empty() {
            model_id.to_string()
        } else {
            format!("{provider}/{model_id}")
        });
    }

    let model = data.get("model")?;
    let model_id = model
        .get("modelID")
        .or_else(|| model.get("id"))
        .and_then(|value| value.as_str())?;
    let provider = model
        .get("providerID")
        .and_then(|value| value.as_str())
        .unwrap_or("");
    Some(if provider.is_empty() {
        model_id.to_string()
    } else {
        format!("{provider}/{model_id}")
    })
}

fn source_contexts_for_session(session: &OpenCodeSessionRecord) -> Vec<ImportedSourceContext> {
    let mut contexts = Vec::new();
    let directory = session.directory.trim();
    if !directory.is_empty() {
        let name = directory
            .trim_end_matches(['/', '\\'])
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(directory)
            .to_string();
        contexts.push(ImportedSourceContext {
            context_type: "folder".to_string(),
            external_id: session.project_id.clone(),
            name,
            path: Some(directory.to_string()),
            raw_json: None,
        });
    }
    if let Some(agent) = session.agent.as_deref().filter(|value| !value.is_empty()) {
        contexts.push(ImportedSourceContext {
            context_type: "agent".to_string(),
            external_id: None,
            name: agent.to_string(),
            path: None,
            raw_json: None,
        });
    }
    contexts
}

fn fallback_title(session: &OpenCodeSessionRecord) -> String {
    let title = session.title.trim();
    if !title.is_empty() && !title.starts_with("New session") {
        return title.to_string();
    }
    let dir_name = session
        .directory
        .trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("OpenCode");
    if title.is_empty() {
        format!("OpenCode · {dir_name}")
    } else {
        format!("{title} · {dir_name}")
    }
}

fn normalize_role(role: &str) -> &str {
    match role.to_ascii_lowercase().as_str() {
        "user" | "human" => "user",
        "system" | "developer" => "system",
        _ => "assistant",
    }
}

fn ms_to_seconds(ms: i64) -> f64 {
    if ms > 10_000_000_000 {
        ms as f64 / 1000.0
    } else {
        ms as f64
    }
}

fn truncate(text: &str, max_chars: usize) -> String {
    let count = text.chars().count();
    if count <= max_chars {
        return text.to_string();
    }
    let truncated: String = text.chars().take(max_chars).collect();
    format!("{truncated}…")
}

fn compact_json(value: &Value, max_chars: usize) -> String {
    match value {
        Value::String(text) => truncate(text, max_chars),
        Value::Object(map) if map.len() <= 4 => {
            let parts: Vec<String> = map
                .iter()
                .filter_map(|(key, item)| {
                    let rendered = match item {
                        Value::String(text) => truncate(text, 80),
                        Value::Number(number) => number.to_string(),
                        Value::Bool(flag) => flag.to_string(),
                        _ => return None,
                    };
                    Some(format!("{key}={rendered}"))
                })
                .collect();
            truncate(&parts.join(", "), max_chars)
        }
        _ => truncate(&value.to_string(), max_chars),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn renders_text_and_tool_parts() {
        let parts = vec![
            OpenCodePartRecord {
                id: "p1".into(),
                message_id: "m1".into(),
                time_created: 1,
                data: json!({"type": "text", "text": "hello"}),
            },
            OpenCodePartRecord {
                id: "p2".into(),
                message_id: "m1".into(),
                time_created: 2,
                data: json!({
                    "type": "tool",
                    "tool": "read",
                    "state": {
                        "status": "completed",
                        "title": "file.rs",
                        "input": {"filePath": "src/main.rs"},
                        "output": "fn main() {}"
                    }
                }),
            },
        ];
        let content = render_parts(&parts);
        assert!(content.contains("hello"));
        assert!(content.contains("Tool `read`"));
        assert!(content.contains("fn main() {}"));
    }

    #[test]
    fn converts_millis_timestamps() {
        assert!((ms_to_seconds(1_784_133_390_892) - 1_784_133_390.892).abs() < 0.001);
        assert!((ms_to_seconds(1_700_000_000) - 1_700_000_000.0).abs() < f64::EPSILON);
    }
}
