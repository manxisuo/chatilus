use std::collections::HashSet;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::domain::ports::{
    ImportedAttachment, ImportedConversation, ImportedMessage, ImportedSourceContext,
};
use crate::error::AppResult;

use super::attachments::materialize_image_part;
use super::db::{load_session_index, session_should_import, MiniMaxSessionMeta};
use super::resolve::list_session_dirs;

pub fn parse_minimax_home(home: &Path, cache_root: &Path) -> AppResult<Vec<ImportedConversation>> {
    let index = load_session_index(home);
    let mut conversations = Vec::new();

    for session_dir in list_session_dirs(home) {
        let Some(session_id) = session_id_for_dir(&session_dir, &index) else {
            continue;
        };
        let meta = index.get(&session_id);
        if !session_should_import(meta) {
            continue;
        }
        if let Some(conversation) = session_dir_to_conversation(&session_dir, &session_id, meta, cache_root)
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
        return Err(format!("MiniMax Code 会话里没有可导入的消息: {}", home.display()).into());
    }
    Ok(conversations)
}

fn session_dir_to_conversation(
    session_dir: &Path,
    session_id: &str,
    meta: Option<&MiniMaxSessionMeta>,
    cache_root: &Path,
) -> Option<ImportedConversation> {
    let records = load_session_records(session_dir);
    if records.is_empty() {
        return None;
    }

    let mut messages = Vec::new();
    let mut model = meta.and_then(|item| item.model.clone());
    let mut first_user = None;
    let mut created = meta.and_then(|item| item.created_at_ms);
    let mut updated = meta.and_then(|item| item.updated_at_ms);

    for record in records {
        if model.is_none() {
            model = record
                .message
                .get("model")
                .and_then(Value::as_str)
                .map(|model_id| match record.message.get("provider").and_then(Value::as_str) {
                    Some(provider) if !provider.trim().is_empty() => {
                        format!("{}/{}", provider.trim(), model_id)
                    }
                    _ => model_id.to_string(),
                });
        }
        if let Some(timestamp) = json_i64(&record.message, "timestamp") {
            created = Some(created.map_or(timestamp, |value| value.min(timestamp)));
            updated = Some(updated.map_or(timestamp, |value| value.max(timestamp)));
        }
        if let Some(message) = record_to_message(&record, session_id, cache_root) {
            if first_user.is_none() && message.role == "user" {
                first_user = Some(first_line(&message.content));
            }
            messages.push(message);
        }
    }

    if messages.is_empty() {
        return None;
    }

    Some(ImportedConversation {
        id: session_id.to_string(),
        title: conversation_title(meta, first_user.as_deref()),
        create_time: created.map(ms_to_seconds),
        update_time: updated.or(created).map(ms_to_seconds),
        model,
        messages,
        source_contexts: source_contexts(meta),
    })
}

struct SessionRecord {
    message_id: String,
    message: Value,
    raw: String,
}

fn load_session_records(session_dir: &Path) -> Vec<SessionRecord> {
    let mut seen = HashSet::new();
    let mut records = Vec::new();
    for path in transcript_files(session_dir) {
        append_jsonl(&path, &mut seen, &mut records);
    }
    records
}

fn transcript_files(session_dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let snapshots = session_dir.join("snapshots");
    if snapshots.is_dir() {
        if let Ok(entries) = std::fs::read_dir(&snapshots) {
            let mut snaps: Vec<PathBuf> = entries
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| {
                    path.file_name()
                        .and_then(|name| name.to_str())
                        .is_some_and(|name| name.starts_with('g') && name.ends_with(".jsonl"))
                })
                .collect();
            snaps.sort();
            files.extend(snaps);
        }
    }
    files.push(session_dir.join("messages.jsonl"));
    files
}

fn append_jsonl(path: &Path, seen: &mut HashSet<String>, records: &mut Vec<SessionRecord>) {
    let Ok(file) = File::open(path) else {
        return;
    };
    for line in BufReader::new(file).lines().map_while(Result::ok) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(value) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        let Some(message) = value.get("message").cloned() else {
            continue;
        };
        let message_id = value
            .get("message_id")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| format!("anon-{}", records.len()));
        if !seen.insert(message_id.clone()) {
            continue;
        }
        records.push(SessionRecord {
            message_id,
            message,
            raw: trimmed.to_string(),
        });
    }
}

fn record_to_message(
    record: &SessionRecord,
    session_id: &str,
    cache_root: &Path,
) -> Option<ImportedMessage> {
    let role = record.message.get("role").and_then(Value::as_str)?;
    match role {
        "custom" => None,
        "user" if is_compaction_marker(&record.message) => {
            compaction_from_marker(record)
        }
        "user" => {
            let (content, attachments) =
                render_user_message(&record.message, session_id, &record.message_id, cache_root);
            message_if_present(record, "user", content, attachments)
        }
        "assistant" => {
            let (content, attachments) = render_assistant_message(
                &record.message,
                session_id,
                &record.message_id,
                cache_root,
            );
            message_if_present(record, "assistant", content, attachments)
        }
        "toolResult" => {
            let (content, attachments) =
                render_tool_result(&record.message, session_id, &record.message_id, cache_root);
            message_if_present(record, "tool", content, attachments)
        }
        "compactionSummary" => {
            let summary = record
                .message
                .get("summary")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            message_if_present(
                record,
                "system",
                if summary.is_empty() {
                    String::new()
                } else {
                    format!("_Compaction:_\n{summary}")
                },
                Vec::new(),
            )
        }
        _ => None,
    }
}

fn message_if_present(
    record: &SessionRecord,
    role: &str,
    content: String,
    attachments: Vec<ImportedAttachment>,
) -> Option<ImportedMessage> {
    if content.trim().is_empty() && attachments.is_empty() {
        return None;
    }
    Some(ImportedMessage {
        id: record.message_id.clone(),
        role: role.to_string(),
        content,
        create_time: json_i64(&record.message, "timestamp").map(ms_to_seconds),
        raw_json: record.raw.clone(),
        attachments,
    })
}

fn render_user_message(
    message: &Value,
    session_id: &str,
    message_id: &str,
    cache_root: &Path,
) -> (String, Vec<ImportedAttachment>) {
    let mut attachments = Vec::new();
    collect_images(
        message.get("content"),
        session_id,
        message_id,
        cache_root,
        "user",
        &mut attachments,
    );
    (user_text(message), attachments)
}

fn render_assistant_message(
    message: &Value,
    session_id: &str,
    message_id: &str,
    cache_root: &Path,
) -> (String, Vec<ImportedAttachment>) {
    let mut blocks = Vec::new();
    let mut attachments = Vec::new();
    if let Some(parts) = message.get("content").and_then(Value::as_array) {
        for (index, part) in parts.iter().enumerate() {
            match part.get("type").and_then(Value::as_str).unwrap_or("") {
                "thinking" => {
                    if let Some(text) = part.get("thinking").and_then(Value::as_str) {
                        let trimmed = text.trim();
                        if !trimmed.is_empty() {
                            blocks.push(format!("_Thinking:_\n{trimmed}"));
                        }
                    }
                }
                "text" => {
                    if let Some(text) = part.get("text").and_then(Value::as_str) {
                        let trimmed = text.trim();
                        if !trimmed.is_empty() {
                            blocks.push(trimmed.to_string());
                        }
                    }
                }
                "toolCall" => {
                    if let Some(block) = render_tool_call(part) {
                        blocks.push(block);
                    }
                }
                "image" => {
                    if let Some(attachment) = image_attachment(
                        part,
                        session_id,
                        message_id,
                        index,
                        cache_root,
                        "assistant",
                    ) {
                        blocks.push("🖼 image".to_string());
                        attachments.push(attachment);
                    }
                }
                _ => {}
            }
        }
    } else if let Some(text) = message.get("content").and_then(Value::as_str) {
        let trimmed = text.trim();
        if !trimmed.is_empty() {
            blocks.push(trimmed.to_string());
        }
    }
    if let Some(error) = message.get("errorMessage").and_then(Value::as_str) {
        let trimmed = error.trim();
        if !trimmed.is_empty() {
            blocks.push(format!("⚠️ {trimmed}"));
        }
    }
    (blocks.join("\n\n"), attachments)
}

fn render_tool_result(
    message: &Value,
    session_id: &str,
    message_id: &str,
    cache_root: &Path,
) -> (String, Vec<ImportedAttachment>) {
    let tool = message
        .get("toolName")
        .and_then(Value::as_str)
        .unwrap_or("tool");
    let is_error = message
        .get("isError")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let mut blocks = vec![if is_error {
        format!("**Tool `{tool}`** (error)")
    } else {
        format!("**Tool `{tool}`**")
    }];
    let mut attachments = Vec::new();

    match message.get("content") {
        Some(Value::String(text)) => {
            let trimmed = strip_runtime_blocks(text);
            if !trimmed.is_empty() {
                blocks.push(format!("```\n{}\n```", truncate(&trimmed, 2000)));
            }
        }
        Some(Value::Array(parts)) => {
            for (index, part) in parts.iter().enumerate() {
                match part.get("type").and_then(Value::as_str).unwrap_or("") {
                    "text" => {
                        if let Some(text) = part.get("text").and_then(Value::as_str) {
                            let trimmed = strip_runtime_blocks(text);
                            if !trimmed.is_empty() {
                                blocks.push(format!("```\n{}\n```", truncate(&trimmed, 2000)));
                            }
                        }
                    }
                    "image" => {
                        if let Some(attachment) = image_attachment(
                            part,
                            session_id,
                            message_id,
                            index,
                            cache_root,
                            "assistant",
                        ) {
                            blocks.push("🖼 image".to_string());
                            attachments.push(attachment);
                        }
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }

    (blocks.join("\n"), attachments)
}

fn render_tool_call(part: &Value) -> Option<String> {
    let name = part.get("name").and_then(Value::as_str).unwrap_or("tool");
    let mut lines = vec![format!("**Tool `{name}`**")];
    if let Some(arguments) = part.get("arguments") {
        let rendered = compact_json(arguments, 400);
        if !rendered.is_empty() {
            lines.push(format!("Input: `{rendered}`"));
        }
    }
    Some(lines.join("\n"))
}

fn collect_images(
    content: Option<&Value>,
    session_id: &str,
    message_id: &str,
    cache_root: &Path,
    role: &str,
    attachments: &mut Vec<ImportedAttachment>,
) {
    let Some(parts) = content.and_then(Value::as_array) else {
        return;
    };
    for (index, part) in parts.iter().enumerate() {
        if part.get("type").and_then(Value::as_str) != Some("image") {
            continue;
        }
        if let Some(attachment) =
            image_attachment(part, session_id, message_id, index, cache_root, role)
        {
            attachments.push(attachment);
        }
    }
}

fn image_attachment(
    part: &Value,
    session_id: &str,
    message_id: &str,
    index: usize,
    cache_root: &Path,
    role: &str,
) -> Option<ImportedAttachment> {
    let data = part.get("data").and_then(Value::as_str)?;
    let mime = part
        .get("mimeType")
        .or_else(|| part.get("mediaType"))
        .and_then(Value::as_str)
        .unwrap_or("image/png");
    materialize_image_part(data, mime, cache_root, session_id, message_id, index, role)
}

fn user_text(message: &Value) -> String {
    if let Some(text) = message.get("genuineUserQueryText").and_then(Value::as_str) {
        return text.trim().to_string();
    }
    let joined = joined_text(message.get("content"));
    if let Some(range) = message.get("canonicalTextRange") {
        if let Some(cut) = canonical_text(&joined, range) {
            return cut.trim().to_string();
        }
    }
    let stripped = strip_runtime_blocks(&joined);
    if looks_like_cron_prompt(&stripped) {
        String::new()
    } else {
        stripped
    }
}

fn joined_text(content: Option<&Value>) -> String {
    match content {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Array(parts)) => parts
            .iter()
            .filter(|part| part.get("type").and_then(Value::as_str) == Some("text"))
            .filter_map(|part| part.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

fn canonical_text(text: &str, range: &Value) -> Option<String> {
    let start = json_usize(range.get("startOffset")?)?;
    let end = json_usize(range.get("endOffset")?)?;
    if end < start {
        return None;
    }
    let units: Vec<u16> = text.encode_utf16().collect();
    if end > units.len() {
        return None;
    }
    String::from_utf16(&units[start..end]).ok()
}

fn strip_runtime_blocks(text: &str) -> String {
    let mut cleaned = text.to_string();
    for tag in ["system-reminder", "background-task-finished"] {
        cleaned = strip_tag_blocks(&cleaned, tag);
    }
    cleaned.trim().to_string()
}

fn strip_tag_blocks(text: &str, tag: &str) -> String {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut output = String::new();
    let lower = text.to_ascii_lowercase();
    let open_lower = open.to_ascii_lowercase();
    let close_lower = close.to_ascii_lowercase();
    let mut cursor = 0;
    while let Some(rel) = lower[cursor..].find(&open_lower) {
        let start = cursor + rel;
        output.push_str(&text[cursor..start]);
        let after_open = start + open.len();
        if let Some(self_close) = text[after_open..].find("/>") {
            let close_tag = text[after_open..].find('>');
            if close_tag.is_some_and(|idx| self_close < idx) {
                cursor = after_open + self_close + 2;
                continue;
            }
        }
        if let Some(rel_close) = lower[after_open..].find(&close_lower) {
            cursor = after_open + rel_close + close.len();
        } else {
            cursor = text.len();
            break;
        }
    }
    output.push_str(&text[cursor..]);
    output
}

fn looks_like_cron_prompt(text: &str) -> bool {
    let trimmed = text.trim_start();
    trimmed.starts_with("[System CronTask") || trimmed.starts_with("[Cron Report")
}

fn is_compaction_marker(message: &Value) -> bool {
    match message.get("archonCompaction") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(flag)) => *flag,
        Some(Value::String(text)) => !text.is_empty(),
        Some(Value::Number(number)) => number.as_f64().unwrap_or(1.0) != 0.0,
        Some(_) => true,
    }
}

fn compaction_from_marker(record: &SessionRecord) -> Option<ImportedMessage> {
    if record.message.get("archonLegacyContextBoundary").is_some() {
        return None;
    }
    let summary = record
        .message
        .get("archonCompaction")
        .and_then(|value| value.get("summary"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    message_if_present(
        record,
        "system",
        if summary.is_empty() {
            String::new()
        } else {
            format!("_Compaction:_\n{summary}")
        },
        Vec::new(),
    )
}

fn session_id_for_dir(
    session_dir: &Path,
    index: &std::collections::HashMap<String, MiniMaxSessionMeta>,
) -> Option<String> {
    if let Some(manifest) = std::fs::read_to_string(session_dir.join("manifest.json"))
        .ok()
        .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
    {
        if let Some(id) = manifest.get("sessionId").and_then(Value::as_str) {
            let trimmed = id.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }

    if let Some(relative) = history_relative_dir(session_dir) {
        if let Some((id, _)) = index
            .iter()
            .find(|(_, meta)| meta.history_relative_dir.as_deref() == Some(relative.as_str()))
        {
            return Some(id.clone());
        }
    }

    decode_session_id_from_dir_name(session_dir)
}

fn history_relative_dir(session_dir: &Path) -> Option<String> {
    let day = session_dir.file_name()?.to_str()?;
    let date = session_dir.parent()?.file_name()?.to_str()?;
    let month = session_dir.parent()?.parent()?.file_name()?.to_str()?;
    let year = session_dir
        .parent()?
        .parent()?
        .parent()?
        .file_name()?
        .to_str()?;
    Some(format!("{year}/{month}/{date}/{day}"))
}

fn decode_session_id_from_dir_name(session_dir: &Path) -> Option<String> {
    use base64::Engine;
    let name = session_dir.file_name()?.to_str()?;
    let encoded = name.rsplit_once("session_")?.1.trim_end_matches('=');
    for engine in [
        &base64::engine::general_purpose::URL_SAFE_NO_PAD,
        &base64::engine::general_purpose::STANDARD_NO_PAD,
    ] {
        if let Ok(bytes) = engine.decode(encoded) {
            if let Ok(id) = String::from_utf8(bytes) {
                let trimmed = id.trim();
                if !trimmed.is_empty() {
                    return Some(trimmed.to_string());
                }
            }
        }
    }
    None
}

fn conversation_title(meta: Option<&MiniMaxSessionMeta>, first_user: Option<&str>) -> String {
    if let Some(title) = meta.and_then(|item| item.title.as_deref()) {
        if !title.eq_ignore_ascii_case("New session") {
            return title.to_string();
        }
    }
    if let Some(text) = first_user.map(str::trim).filter(|value| !value.is_empty()) {
        return truncate(text, 80);
    }
    "MiniMax Code".to_string()
}

fn source_contexts(meta: Option<&MiniMaxSessionMeta>) -> Vec<ImportedSourceContext> {
    let Some(meta) = meta else {
        return Vec::new();
    };
    let mut contexts = Vec::new();
    if !meta.is_default_workspace {
        let directory = meta
            .project_workspace_dir
            .as_deref()
            .or(meta.workspace_dir.as_deref())
            .unwrap_or("")
            .trim();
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
    }
    if let Some(agent) = meta.agent_name.as_deref() {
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

fn compact_json(value: &Value, max: usize) -> String {
    let rendered = match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    };
    truncate(rendered.trim(), max)
}

fn truncate(text: &str, max: usize) -> String {
    let count = text.chars().count();
    if count <= max {
        return text.to_string();
    }
    let clipped: String = text.chars().take(max.saturating_sub(1)).collect();
    format!("{clipped}…")
}

fn first_line(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or(text)
        .to_string()
}

fn json_i64(value: &Value, key: &str) -> Option<i64> {
    match value.get(key)? {
        Value::Number(number) => number.as_i64().or_else(|| number.as_f64().map(|item| item as i64)),
        Value::String(text) => text.parse().ok(),
        _ => None,
    }
}

fn json_usize(value: &Value) -> Option<usize> {
    match value {
        Value::Number(number) => number
            .as_u64()
            .map(|item| item as usize)
            .or_else(|| number.as_i64().and_then(|item| usize::try_from(item).ok())),
        _ => None,
    }
}

fn ms_to_seconds(ms: i64) -> f64 {
    if ms > 10_000_000_000 {
        ms as f64 / 1000.0
    } else {
        ms as f64
    }
}
