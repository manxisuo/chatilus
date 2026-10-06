use std::path::Path;

use serde_json::Value;

use crate::domain::ports::{
    ImportedAttachment, ImportedConversation, ImportedMessage, ImportedSourceContext,
};
use crate::error::AppResult;

use super::attachments::{attachment_for_existing_file, materialize_data_url};
use super::db::{
    list_messages_for_session, list_parts_for_message, MimoMessageRecord, MimoPartRecord,
    MimoSessionRecord,
};

pub fn session_to_conversation(
    conn: &rusqlite::Connection,
    session: &MimoSessionRecord,
    cache_root: &Path,
) -> AppResult<Option<ImportedConversation>> {
    let message_rows = list_messages_for_session(conn, &session.id)?;
    let mut messages = Vec::new();
    let mut agents = Vec::new();

    for message_row in &message_rows {
        remember_agent(&mut agents, &message_row.data);
        let parts = list_parts_for_message(conn, &message_row.id)?;
        if let Some(message) = message_to_imported(message_row, &parts, &session.id, cache_root) {
            messages.push(message);
        }
    }

    if messages.is_empty() {
        return Ok(None);
    }

    let model = messages.iter().rev().find_map(|message| {
        serde_json::from_str::<Value>(&message.raw_json)
            .ok()
            .as_ref()
            .and_then(message_model_from_data)
    });

    Ok(Some(ImportedConversation {
        id: session.id.clone(),
        title: fallback_title(session),
        create_time: Some(ms_to_seconds(session.time_created)),
        update_time: Some(ms_to_seconds(session.time_updated)),
        model,
        messages,
        source_contexts: source_contexts_for_session(session, &agents),
    }))
}

fn message_to_imported(
    message: &MimoMessageRecord,
    parts: &[MimoPartRecord],
    session_id: &str,
    cache_root: &Path,
) -> Option<ImportedMessage> {
    let role = message
        .data
        .get("role")
        .and_then(|value| value.as_str())
        .map(normalize_role)
        .unwrap_or("assistant");

    let (content, attachments) = render_parts(parts, session_id, cache_root, role);
    if content.trim().is_empty() && attachments.is_empty() {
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
        attachments,
    })
}

fn render_parts(
    parts: &[MimoPartRecord],
    session_id: &str,
    cache_root: &Path,
    role: &str,
) -> (String, Vec<ImportedAttachment>) {
    let mut blocks = Vec::new();
    let mut attachments = Vec::new();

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
            "patch" => {
                if let Some(block) = render_patch_part(&part.data) {
                    blocks.push(block);
                }
            }
            "file" => {
                if let Some((label, attachment)) =
                    render_file_part(&part.data, session_id, &part.id, cache_root, role)
                {
                    blocks.push(label);
                    if let Some(attachment) = attachment {
                        attachments.push(attachment);
                    }
                }
            }
            "step-start" | "step-finish" => {}
            _ => {}
        }
    }

    (blocks.join("\n\n"), attachments)
}

fn render_file_part(
    data: &Value,
    session_id: &str,
    part_id: &str,
    cache_root: &Path,
    role: &str,
) -> Option<(String, Option<ImportedAttachment>)> {
    let name = data
        .get("filename")
        .and_then(|value| value.as_str())
        .filter(|value| !value.trim().is_empty())
        .unwrap_or("file");
    let url = data
        .get("url")
        .and_then(|value| value.as_str())
        .unwrap_or("");
    let attachment = if url.starts_with("data:") {
        materialize_data_url(url, cache_root, session_id, part_id, role)
    } else {
        attachment_for_existing_file(url, role)
    };
    Some((format!("📎 `{name}`"), attachment))
}

fn render_patch_part(data: &Value) -> Option<String> {
    let files = data.get("files")?.as_array()?;
    let paths: Vec<&str> = files
        .iter()
        .filter_map(|item| item.as_str())
        .map(str::trim)
        .filter(|path| !path.is_empty())
        .take(12)
        .collect();
    if paths.is_empty() {
        return None;
    }
    let mut lines = vec!["**Patch**".to_string()];
    for path in paths {
        lines.push(format!("- `{}`", truncate(path, 180)));
    }
    if files.len() > 12 {
        lines.push(format!("- … {} more", files.len() - 12));
    }
    Some(lines.join("\n"))
}

fn render_tool_part(data: &Value) -> Option<String> {
    let tool = data
        .get("tool")
        .and_then(|value| value.as_str())
        .unwrap_or("tool");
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

    if let Some(error) = state.get("error").and_then(|value| value.as_str()) {
        let trimmed = error.trim();
        if !trimmed.is_empty() {
            lines.push(format!("⚠️ {}", truncate(trimmed, 400)));
        }
    }

    Some(lines.join("\n"))
}

fn extract_error_text(data: &Value) -> Option<String> {
    let error = data.get("error")?;
    if error.is_null() {
        return None;
    }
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

fn message_model_from_data(data: &Value) -> Option<String> {
    if let Some(model_id) = data.get("modelID").and_then(|value| value.as_str()) {
        return Some(format_model(
            data.get("providerID").and_then(|value| value.as_str()),
            model_id,
        ));
    }

    let model = data.get("model")?;
    let model_id = model
        .get("modelID")
        .or_else(|| model.get("id"))
        .and_then(|value| value.as_str())?;
    Some(format_model(
        model.get("providerID").and_then(|value| value.as_str()),
        model_id,
    ))
}

fn format_model(provider: Option<&str>, model_id: &str) -> String {
    match provider.map(str::trim).filter(|value| !value.is_empty()) {
        Some(provider) => format!("{provider}/{model_id}"),
        None => model_id.to_string(),
    }
}

fn source_contexts_for_session(
    session: &MimoSessionRecord,
    agents: &[String],
) -> Vec<ImportedSourceContext> {
    let mut contexts = Vec::new();
    let directory = session.directory.trim();
    if !directory.is_empty() && directory != "/" && directory != "." {
        let name = directory
            .trim_end_matches(['/', '\\'])
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(directory)
            .to_string();
        if !name.is_empty() {
            contexts.push(ImportedSourceContext {
                context_type: "folder".to_string(),
                external_id: session.project_id.clone(),
                name,
                path: Some(directory.to_string()),
                raw_json: None,
            });
        }
    }
    for agent in agents.iter().take(6) {
        contexts.push(ImportedSourceContext {
            context_type: "agent".to_string(),
            external_id: None,
            name: agent.clone(),
            path: None,
            raw_json: None,
        });
    }
    contexts
}

fn remember_agent(agents: &mut Vec<String>, data: &Value) {
    let Some(agent) = data.get("agent").and_then(|value| value.as_str()) else {
        return;
    };
    let agent = agent.trim();
    if agent.is_empty() || agents.iter().any(|existing| existing == agent) {
        return;
    }
    agents.push(agent.to_string());
}

fn fallback_title(session: &MimoSessionRecord) -> String {
    let title = session.title.trim();
    if !title.is_empty() && !title.eq_ignore_ascii_case("New session") {
        return title.to_string();
    }
    let dir_name = session
        .directory
        .trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .filter(|name| !name.is_empty())
        .unwrap_or("MiMo");
    if title.is_empty() {
        format!("MiMo · {dir_name}")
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

    fn part(id: &str, data: Value) -> MimoPartRecord {
        MimoPartRecord {
            id: id.into(),
            message_id: "m1".into(),
            time_created: 1,
            data,
        }
    }

    #[test]
    fn renders_text_tool_and_patch_without_embedding_data_urls() {
        let cache = std::env::temp_dir().join(format!(
            "chatlens-mimo-parse-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis()
        ));
        let png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
        let parts = vec![
            part("p1", json!({"type": "text", "text": "hello"})),
            part(
                "p2",
                json!({
                    "type": "tool",
                    "tool": "read",
                    "state": {
                        "status": "completed",
                        "title": "file.rs",
                        "input": {"filePath": "src/main.rs"},
                        "output": "fn main() {}"
                    }
                }),
            ),
            part("p3", json!({"type": "patch", "files": ["src/main.rs"]})),
            part(
                "p4",
                json!({
                    "type": "file",
                    "filename": "shot.png",
                    "mime": "image/png",
                    "url": format!("data:image/png;base64,{png}")
                }),
            ),
        ];

        let (content, attachments) = render_parts(&parts, "ses_desktop", &cache, "user");
        assert!(content.contains("hello"));
        assert!(content.contains("Tool `read`"));
        assert!(content.contains("**Patch**"));
        assert!(content.contains("src/main.rs"));
        assert!(content.contains("shot.png"));
        assert!(!content.contains("base64"));
        assert_eq!(attachments.len(), 1);
        let _ = std::fs::remove_dir_all(cache);
    }

    #[test]
    fn reads_provider_and_model_from_message_data() {
        let data = json!({"providerID": "xiaomi", "modelID": "mimo-v2-pro"});
        assert_eq!(
            message_model_from_data(&data).as_deref(),
            Some("xiaomi/mimo-v2-pro")
        );
    }
}
