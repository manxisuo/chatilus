use std::collections::HashMap;
use std::path::Path;

use serde_json::Value;

use crate::domain::ports::{
    ImportedAttachment, ImportedConversation, ImportedMessage, ImportedSourceContext,
};
use crate::error::AppResult;

use super::resolve::{attachment_cache_dir, is_roster_key, list_grokbot_blobs, transcript_id};

struct RosterRow {
    name: String,
    title: String,
    path: String,
    harness: String,
    created_at: Option<i64>,
    updated_at: Option<i64>,
}

pub fn parse_grokbot_dir(dir: &Path) -> AppResult<Vec<ImportedConversation>> {
    let blobs = list_grokbot_blobs(dir);
    if blobs.is_empty() {
        return Err(format!("未找到 Grok Bot 会话数据: {}", dir.display()).into());
    }

    let roster = load_roster(&blobs);
    let cache_dir = attachment_cache_dir(dir);
    let mut conversations = Vec::new();

    for blob in &blobs {
        let Some(id) = transcript_id(&blob.key) else {
            continue;
        };
        let Ok(raw) = std::fs::read_to_string(&blob.path) else {
            continue;
        };
        let Ok(value) = serde_json::from_str::<Value>(&raw) else {
            continue;
        };
        if let Some(conversation) =
            build_conversation(id, &value, roster.get(id), cache_dir.as_deref())
        {
            conversations.push(conversation);
        }
    }

    conversations.sort_by(|left, right| {
        right
            .update_time
            .partial_cmp(&left.update_time)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| left.title.cmp(&right.title))
    });

    if conversations.is_empty() {
        return Err(format!("Grok Bot 会话里没有可导入的消息: {}", dir.display()).into());
    }
    Ok(conversations)
}

fn load_roster(blobs: &[super::resolve::GrokBotBlob]) -> HashMap<String, RosterRow> {
    let mut rows = HashMap::new();
    for blob in blobs {
        if !is_roster_key(&blob.key) {
            continue;
        }
        let Ok(raw) = std::fs::read_to_string(&blob.path) else {
            continue;
        };
        let Ok(value) = serde_json::from_str::<Value>(&raw) else {
            continue;
        };
        let Some(entries) = value
            .pointer("/value/rows")
            .and_then(|item| item.as_array())
        else {
            continue;
        };
        for entry in entries {
            let Some(id) = entry.get("id").and_then(|item| item.as_str()) else {
                continue;
            };
            rows.insert(
                id.to_string(),
                RosterRow {
                    name: json_string(entry, "name"),
                    title: json_string(entry, "title"),
                    path: json_string(entry, "path"),
                    harness: json_string(entry, "harness"),
                    created_at: json_i64(entry, "createdAt"),
                    updated_at: json_i64(entry, "lastActivityAt")
                        .or_else(|| json_i64(entry, "updatedAt")),
                },
            );
        }
    }
    rows
}

fn build_conversation(
    id: &str,
    value: &Value,
    roster: Option<&RosterRow>,
    cache_dir: Option<&Path>,
) -> Option<ImportedConversation> {
    let mut entries = value
        .pointer("/value/entries")
        .and_then(|item| item.as_array())
        .cloned()
        .unwrap_or_default();
    entries.sort_by(|left, right| {
        json_i64(left, "seq")
            .unwrap_or(0)
            .cmp(&json_i64(right, "seq").unwrap_or(0))
            .then_with(|| {
                json_i64(left, "timestampMs")
                    .unwrap_or(0)
                    .cmp(&json_i64(right, "timestampMs").unwrap_or(0))
            })
    });

    let mut messages = Vec::new();
    for entry in &entries {
        if let Some(message) = entry_to_message(entry, cache_dir) {
            messages.push(message);
        }
    }
    if messages.is_empty() {
        return None;
    }

    let created = roster.and_then(|row| row.created_at).or_else(|| {
        messages
            .first()
            .and_then(|message| message.create_time.map(|time| (time * 1000.0) as i64))
    });
    let updated = roster.and_then(|row| row.updated_at).or(created);

    Some(ImportedConversation {
        id: id.to_string(),
        title: conversation_title(id, roster, &messages),
        create_time: created.map(ms_to_seconds),
        update_time: updated.map(ms_to_seconds),
        model: roster.and_then(|row| nonempty(&row.harness).map(str::to_string)),
        messages,
        source_contexts: source_contexts(roster),
    })
}

fn entry_to_message(entry: &Value, cache_dir: Option<&Path>) -> Option<ImportedMessage> {
    let kind = entry
        .get("kind")
        .and_then(|item| item.as_str())
        .unwrap_or("");
    let (role, content, attachments) = match kind {
        "message" => render_role_message(entry, cache_dir)?,
        "send-message" => render_send_message(entry, cache_dir)?,
        "event" => ("system".to_string(), render_event(entry)?, Vec::new()),
        _ => return None,
    };
    if content.trim().is_empty() && attachments.is_empty() {
        return None;
    }
    let id = entry
        .get("id")
        .and_then(|item| item.as_str())
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| format!("seq-{}", json_i64(entry, "seq").unwrap_or(0)));
    Some(ImportedMessage {
        id,
        role,
        content,
        create_time: json_i64(entry, "timestampMs").map(ms_to_seconds),
        raw_json: serde_json::to_string(entry).unwrap_or_else(|_| "{}".to_string()),
        attachments,
    })
}

fn render_role_message(
    entry: &Value,
    cache_dir: Option<&Path>,
) -> Option<(String, String, Vec<ImportedAttachment>)> {
    // `fromAgent` is the speaker. Grok Bot stores some of those rows as role=user.
    let role = if entry.get("fromAgent").is_some() {
        "assistant"
    } else {
        normalize_role(
            entry
                .get("role")
                .and_then(|item| item.as_str())
                .unwrap_or("assistant"),
        )
    };
    let mut blocks = Vec::new();
    if let Some(text) = first_text(&[
        entry.get("content").and_then(|item| item.as_str()),
        entry.get("richText").and_then(|item| item.as_str()),
    ]) {
        blocks.push(text);
    }
    let attachments = attachments_from_value(entry.get("attachments"), cache_dir, role);
    if let Some(names) = attachment_labels(entry.get("attachments")) {
        blocks.push(names);
    }
    Some((role.to_string(), blocks.join("\n\n"), attachments))
}

fn render_send_message(
    entry: &Value,
    cache_dir: Option<&Path>,
) -> Option<(String, String, Vec<ImportedAttachment>)> {
    let message = entry.get("message")?;
    let message_type = message
        .get("type")
        .and_then(|item| item.as_str())
        .unwrap_or("");
    // Grok Bot stores agent/UI turns as `send-message`. User free-text lives in `message`.
    let role = "assistant";
    let mut blocks = Vec::new();
    let mut attachments = Vec::new();

    match message_type {
        "text" => {
            if let Some(text) = message.get("content").and_then(|item| item.as_str()) {
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    blocks.push(trimmed.to_string());
                }
            }
            attachments.extend(attachments_from_value(
                message.get("images"),
                cache_dir,
                role,
            ));
            if let Some(names) = image_labels(message.get("images")) {
                blocks.push(names);
            }
        }
        "widget" => {
            if let Some(block) = render_widget(message.get("widget")) {
                blocks.push(block);
            }
        }
        "user-form" => {
            if let Some(block) = render_form(message.get("formRequest")) {
                blocks.push(block);
            }
        }
        "connector" => {
            let name = message
                .get("connector")
                .and_then(|item| item.as_str())
                .unwrap_or("connector");
            blocks.push(format!("**Connector** `{name}`"));
        }
        "scm-connect" => {
            let provider = message
                .get("provider")
                .and_then(|item| item.as_str())
                .unwrap_or("scm");
            let intent = message
                .get("intent")
                .and_then(|item| item.as_str())
                .unwrap_or("");
            let repo = message
                .get("repo")
                .and_then(|item| item.as_str())
                .unwrap_or("");
            blocks.push(
                format!("**{provider}** {intent} `{repo}`")
                    .trim()
                    .to_string(),
            );
        }
        "cursor-agent" => {
            let title = message
                .get("title")
                .and_then(|item| item.as_str())
                .filter(|value| !value.trim().is_empty())
                .unwrap_or("Cursor agent");
            blocks.push(format!("**Cursor agent** {title}"));
        }
        "attachment" => {
            let name = message
                .get("file_name")
                .and_then(|item| item.as_str())
                .filter(|value| !value.trim().is_empty())
                .unwrap_or("file");
            blocks.push(format!("📎 `{name}`"));
            if let Some(url) = message.get("url").and_then(|item| item.as_str()) {
                if let Some(attachment) = attachment_from_url(url, name, cache_dir, role) {
                    attachments.push(attachment);
                }
            }
        }
        _ => {
            if let Some(text) = message.get("content").and_then(|item| item.as_str()) {
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    blocks.push(trimmed.to_string());
                }
            }
        }
    }

    if let Some(reply) = entry.get("respondedValue").and_then(|item| item.as_str()) {
        let trimmed = reply.trim();
        if !trimmed.is_empty() {
            blocks.push(format!("**Reply:** {trimmed}"));
        }
    }

    if blocks.is_empty() && attachments.is_empty() {
        return None;
    }
    Some((role.to_string(), blocks.join("\n\n"), attachments))
}

fn render_widget(widget: Option<&Value>) -> Option<String> {
    let widget = widget?;
    let prompt = widget
        .get("prompt")
        .and_then(|item| item.as_str())
        .unwrap_or("Choose");
    let mut lines = vec![format!("**{prompt}**")];
    if let Some(options) = widget.get("options").and_then(|item| item.as_array()) {
        for option in options.iter().take(12) {
            if let Some(label) = option.get("label").and_then(|item| item.as_str()) {
                let trimmed = label.trim();
                if !trimmed.is_empty() {
                    lines.push(format!("- {trimmed}"));
                }
            }
        }
    }
    Some(lines.join("\n"))
}

fn render_form(form: Option<&Value>) -> Option<String> {
    let form = form?;
    let title = form
        .get("title")
        .and_then(|item| item.as_str())
        .unwrap_or("Form");
    let mut lines = vec![format!("**{title}**")];
    if let Some(instruction) = form.get("instruction").and_then(|item| item.as_str()) {
        let trimmed = instruction.trim();
        if !trimmed.is_empty() {
            lines.push(trimmed.to_string());
        }
    }
    if let Some(fields) = form.get("fields").and_then(|item| item.as_array()) {
        for field in fields.iter().take(12) {
            if let Some(label) = field.get("label").and_then(|item| item.as_str()) {
                let trimmed = label.trim();
                if !trimmed.is_empty() {
                    lines.push(format!("- {trimmed}"));
                }
            }
        }
    }
    Some(lines.join("\n"))
}

fn render_event(entry: &Value) -> Option<String> {
    let event = entry.get("event")?;
    let name = event
        .get("automationName")
        .and_then(|item| item.as_str())
        .unwrap_or("")
        .trim();
    let action = event
        .get("action")
        .and_then(|item| item.as_str())
        .unwrap_or("")
        .trim();
    let event_type = event
        .get("type")
        .and_then(|item| item.as_str())
        .unwrap_or("")
        .trim();
    if name.is_empty() && action.is_empty() && event_type.is_empty() {
        return None;
    }
    if !name.is_empty() && !action.is_empty() {
        return Some(format!("**{name}** {action}"));
    }
    let text = [name, action, event_type]
        .into_iter()
        .find(|value| !value.is_empty())
        .unwrap_or("event");
    Some(format!("**Event** {text}"))
}

fn attachments_from_value(
    value: Option<&Value>,
    cache_dir: Option<&Path>,
    role: &str,
) -> Vec<ImportedAttachment> {
    let Some(items) = value.and_then(|item| item.as_array()) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let url = item.get("url").and_then(|value| value.as_str())?;
            let name = item
                .get("file_name")
                .or_else(|| item.get("alt"))
                .and_then(|value| value.as_str())
                .unwrap_or("image");
            attachment_from_url(url, name, cache_dir, role)
        })
        .collect()
}

fn attachment_from_url(
    url: &str,
    name: &str,
    cache_dir: Option<&Path>,
    role: &str,
) -> Option<ImportedAttachment> {
    let file_name = file_name_from_url(url).unwrap_or_else(|| name.to_string());
    if let Some(cache) = cache_dir {
        let cached = cache.join(&file_name);
        if cached.is_file() {
            return Some(local_attachment(cached, role));
        }
    }
    let local = url_to_path(url)?;
    local.is_file().then(|| local_attachment(local, role))
}

fn local_attachment(path: std::path::PathBuf, role: &str) -> ImportedAttachment {
    let display = path.display().to_string();
    ImportedAttachment {
        pointer: display.clone(),
        source: if role == "user" {
            "upload"
        } else {
            "generated"
        }
        .to_string(),
        prompt: None,
        path: Some(display),
    }
}

fn image_labels(value: Option<&Value>) -> Option<String> {
    let items = value?.as_array()?;
    let mut lines = Vec::new();
    for item in items.iter().take(8) {
        let label = item
            .get("alt")
            .or_else(|| item.get("file_name"))
            .and_then(|value| value.as_str())
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
            .or_else(|| {
                item.get("url")
                    .and_then(|value| value.as_str())
                    .and_then(|url| file_name_from_url(url))
            });
        if let Some(label) = label {
            lines.push(format!("📎 `{label}`"));
        }
    }
    (!lines.is_empty()).then(|| lines.join("\n"))
}

fn attachment_labels(value: Option<&Value>) -> Option<String> {
    let items = value?.as_array()?;
    let mut lines = Vec::new();
    for item in items.iter().take(8) {
        let label = item
            .get("file_name")
            .and_then(|value| value.as_str())
            .map(str::to_string)
            .or_else(|| {
                item.get("url")
                    .and_then(|value| value.as_str())
                    .and_then(file_name_from_url)
            });
        if let Some(label) = label.filter(|value| !value.trim().is_empty()) {
            lines.push(format!("📎 `{label}`"));
        }
    }
    (!lines.is_empty()).then(|| lines.join("\n"))
}

fn source_contexts(roster: Option<&RosterRow>) -> Vec<ImportedSourceContext> {
    let Some(roster) = roster else {
        return Vec::new();
    };
    let mut contexts = Vec::new();
    let directory = roster.path.trim();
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
                external_id: None,
                name,
                path: Some(directory.to_string()),
                raw_json: None,
            });
        }
    }
    if let Some(harness) = nonempty(&roster.harness) {
        contexts.push(ImportedSourceContext {
            context_type: "agent".to_string(),
            external_id: None,
            name: harness.to_string(),
            path: None,
            raw_json: None,
        });
    }
    contexts
}

fn conversation_title(
    id: &str,
    roster: Option<&RosterRow>,
    messages: &[ImportedMessage],
) -> String {
    if let Some(roster) = roster {
        if let Some(name) = nonempty(&roster.name) {
            return name.to_string();
        }
        if let Some(title) = nonempty(&roster.title) {
            return title.to_string();
        }
    }
    messages
        .iter()
        .find(|message| message.role == "user")
        .map(|message| truncate(message.content.trim(), 48))
        .filter(|title| !title.is_empty())
        .unwrap_or_else(|| format!("Grok Bot · {id}"))
}

fn first_text(candidates: &[Option<&str>]) -> Option<String> {
    candidates.iter().copied().find_map(|value| {
        let text = value?.trim();
        (!text.is_empty()).then(|| text.to_string())
    })
}

fn file_name_from_url(url: &str) -> Option<String> {
    let path = url.split('?').next().unwrap_or(url);
    let name = path
        .trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .trim();
    (!name.is_empty() && name != "blob:").then(|| name.to_string())
}

fn url_to_path(url: &str) -> Option<std::path::PathBuf> {
    let trimmed = url.trim();
    if let Some(path) = trimmed.strip_prefix("file://") {
        let path = path.trim_start_matches('/');
        let decoded = percent_decode(path);
        if cfg!(target_os = "windows")
            && decoded.len() > 2
            && decoded.as_bytes().get(1) == Some(&b':')
        {
            return Some(std::path::PathBuf::from(decoded));
        }
        if !cfg!(target_os = "windows") {
            return Some(std::path::PathBuf::from(format!("/{decoded}")));
        }
        return None;
    }
    if trimmed.starts_with("data:")
        || trimmed.starts_with("http://")
        || trimmed.starts_with("https://")
    {
        return None;
    }
    Some(std::path::PathBuf::from(trimmed))
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            if let Ok(value) = u8::from_str_radix(
                std::str::from_utf8(&bytes[index + 1..index + 3]).unwrap_or(""),
                16,
            ) {
                out.push(value);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8(out)
        .unwrap_or_else(|error| String::from_utf8_lossy(error.as_bytes()).into_owned())
}

fn json_string(value: &Value, field: &str) -> String {
    value
        .get(field)
        .and_then(|item| item.as_str())
        .unwrap_or("")
        .trim()
        .to_string()
}

fn json_i64(value: &Value, field: &str) -> Option<i64> {
    value
        .get(field)?
        .as_i64()
        .or_else(|| value.get(field)?.as_u64().map(|item| item as i64))
}

fn nonempty(value: &str) -> Option<&str> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then_some(trimmed)
}

fn normalize_role(role: &str) -> &str {
    match role.to_ascii_lowercase().as_str() {
        "user" | "human" => "user",
        "system" => "system",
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
