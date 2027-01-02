use crate::error::AppResult;
use std::fs;
use std::path::Path;

use chrono::DateTime;
use serde_json::Value;

use crate::domain::ports::{ImportedAttachment, ImportedConversation, ImportedMessage};

pub fn parse_claude_export(export_root: &Path) -> AppResult<Vec<ImportedConversation>> {
    let file = export_root.join("conversations.json");
    let raw = fs::read_to_string(&file)
        .map_err(|e| format!("无法读取 Claude 导出文件 ({}): {e}", file.display()))?;
    let items: Vec<Value> = serde_json::from_str(&raw)
        .map_err(|e| format!("Claude 导出 JSON 无效 ({}): {e}", file.display()))?;

    let mut conversations = items
        .iter()
        .filter_map(build_conversation)
        .collect::<Vec<_>>();

    conversations.sort_by(|left, right| {
        right
            .update_time
            .partial_cmp(&left.update_time)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| left.title.cmp(&right.title))
    });

    Ok(conversations)
}

fn build_conversation(item: &Value) -> Option<ImportedConversation> {
    let id = item
        .get("uuid")
        .and_then(|value| value.as_str())?
        .to_string();
    let title = item
        .get("name")
        .and_then(|value| value.as_str())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("Untitled")
        .to_string();
    let create_time = item.get("created_at").and_then(parse_claude_timestamp);
    let update_time = item
        .get("updated_at")
        .and_then(parse_claude_timestamp)
        .or(create_time);

    let messages = item
        .get("chat_messages")
        .and_then(|value| value.as_array())
        .map(|messages| {
            messages
                .iter()
                .filter_map(build_message)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    if messages.is_empty() {
        return None;
    }

    Some(ImportedConversation {
        id,
        title,
        create_time,
        update_time,
        model: None,
        messages,
        source_contexts: Vec::new(),
    })
}

fn build_message(item: &Value) -> Option<ImportedMessage> {
    let id = item
        .get("uuid")
        .and_then(|value| value.as_str())?
        .to_string();
    let role = match item.get("sender").and_then(|value| value.as_str()) {
        Some("human") => "user",
        Some("assistant") => "assistant",
        Some(other) if !other.is_empty() => other,
        _ => return None,
    };

    let content = render_message_content(item);
    let attachments = collect_attachments(item);
    if content.trim().is_empty() && attachments.is_empty() {
        return None;
    }

    Some(ImportedMessage {
        id,
        role: role.to_string(),
        content,
        create_time: item.get("created_at").and_then(parse_claude_timestamp),
        raw_json: item.to_string(),
        attachments,
    })
}

const UNSUPPORTED_EXPORT_BLOCK: &str = "This block is not supported on your current device yet.";

fn render_message_content(item: &Value) -> String {
    if let Some(blocks) = item.get("content").and_then(|value| value.as_array()) {
        if !blocks.is_empty() {
            return render_content_blocks(blocks);
        }
    }

    nonempty_str(item.get("text"))
        .map(strip_unsupported_export_blocks)
        .unwrap_or_default()
}

fn render_content_blocks(blocks: &[Value]) -> String {
    let mut parts = Vec::new();
    let mut seen_svg = std::collections::HashSet::new();

    for block in blocks {
        match block.get("type").and_then(|value| value.as_str()) {
            Some("thinking") => {
                if thinking_hidden(block) {
                    continue;
                }
                if let Some(text) = nonempty_str(block.get("thinking")) {
                    parts.push(text.to_string());
                } else if let Some(summaries) =
                    block.get("summaries").and_then(|value| value.as_array())
                {
                    for summary in summaries {
                        if let Some(text) = nonempty_str(summary.get("summary"))
                            .or_else(|| nonempty_str(Some(summary)))
                        {
                            parts.push(text.to_string());
                        }
                    }
                }
            }
            Some("text") => {
                if let Some(text) = nonempty_str(block.get("text")) {
                    let cleaned = strip_unsupported_export_blocks(text);
                    if !cleaned.is_empty() {
                        parts.push(cleaned);
                    }
                }
            }
            Some("tool_use") => {
                for svg in extract_tool_svgs(block) {
                    if seen_svg.insert(svg.clone()) {
                        parts.push(format!("```svg\n{svg}\n```"));
                    }
                }
            }
            _ => {}
        }
    }

    parts.join("\n\n")
}

fn strip_unsupported_export_blocks(text: &str) -> String {
    let mut output = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("```") {
        output.push_str(&rest[..start]);
        let after_open = &rest[start + 3..];
        let Some(newline) = after_open.find('\n') else {
            output.push_str(&rest[start..]);
            rest = "";
            break;
        };
        let after_lang = &after_open[newline + 1..];
        let Some(end) = after_lang.find("```") else {
            output.push_str(&rest[start..]);
            rest = "";
            break;
        };
        let body = after_lang[..end].trim();
        if body != UNSUPPORTED_EXPORT_BLOCK {
            output.push_str(&rest[start..start + 3 + newline + 1 + end + 3]);
        }
        rest = &after_lang[end + 3..];
    }
    output.push_str(rest);
    output
        .replace(UNSUPPORTED_EXPORT_BLOCK, "")
        .trim()
        .to_string()
}

fn extract_tool_svgs(block: &Value) -> Vec<String> {
    let name = block
        .get("name")
        .and_then(|value| value.as_str())
        .unwrap_or("");
    let input = block.get("input");
    let mut sources = Vec::new();
    match name {
        "visualize:show_widget" => {
            if let Some(source) = input
                .and_then(|value| value.get("widget_code"))
                .and_then(|value| value.as_str())
            {
                sources.push(source.to_string());
            }
        }
        "create_file" => {
            if let Some(source) = input
                .and_then(|value| value.get("file_text"))
                .and_then(|value| value.as_str())
            {
                sources.push(source.to_string());
            }
        }
        "Artifact" => {
            if let Some(edits) = input
                .and_then(|value| value.get("edits"))
                .and_then(|value| value.as_array())
            {
                for edit in edits {
                    if let Some(source) = edit.get("new_str").and_then(|value| value.as_str()) {
                        sources.push(source.to_string());
                    }
                }
            }
        }
        _ => {}
    }

    let mut svgs = Vec::new();
    for source in sources {
        for svg in extract_svg_documents(&source) {
            if let Some(clean) = sanitize_svg(&svg) {
                if is_previewable_svg(&clean) {
                    svgs.push(ensure_svg_xmlns(&clean));
                }
            }
        }
    }
    svgs
}

fn extract_svg_documents(text: &str) -> Vec<String> {
    let mut documents = Vec::new();
    let mut search_from = 0;
    while let Some(start) = find_svg_open(text, search_from) {
        let Some(end) = find_ci(text, "</svg>", start).map(|index| index + "</svg>".len()) else {
            break;
        };
        documents.push(text[start..end].trim().to_string());
        search_from = end;
    }
    documents
}

fn find_svg_open(text: &str, from: usize) -> Option<usize> {
    let mut search_from = from;
    while let Some(start) = find_ci(text, "<svg", search_from) {
        let next = text[start + 4..].chars().next();
        if matches!(next, Some(ch) if ch.is_whitespace() || ch == '>') {
            return Some(start);
        }
        search_from = start + 4;
    }
    None
}

fn find_ci(text: &str, needle: &str, from: usize) -> Option<usize> {
    if from >= text.len() {
        return None;
    }
    text[from..]
        .to_ascii_lowercase()
        .find(&needle.to_ascii_lowercase())
        .map(|index| from + index)
}

fn sanitize_svg(svg: &str) -> Option<String> {
    let mut cleaned = strip_tag_blocks(svg, "script");
    cleaned = strip_tag_blocks(&cleaned, "foreignObject");
    cleaned = strip_event_handlers(&cleaned);
    let lowered = cleaned.to_ascii_lowercase();
    if lowered.contains("javascript:") || lowered.contains("<script") {
        return None;
    }
    if !lowered.contains("<svg") || !lowered.contains("</svg>") {
        return None;
    }
    Some(cleaned)
}

fn svg_open_tag(svg: &str) -> &str {
    match svg.find('>') {
        Some(index) => &svg[..=index],
        None => svg,
    }
}

fn is_previewable_svg(svg: &str) -> bool {
    let open = svg_open_tag(svg).to_ascii_lowercase();
    if open.contains("aria-hidden=\"true\"") || open.contains("aria-hidden='true'") {
        return false;
    }
    let zero_width =
        open.contains("width=\"0\"") || open.contains("width='0'") || open.contains("width=0");
    let zero_height =
        open.contains("height=\"0\"") || open.contains("height='0'") || open.contains("height=0");
    !(zero_width && zero_height)
}

fn ensure_svg_xmlns(svg: &str) -> String {
    let open = svg_open_tag(svg);
    if open.to_ascii_lowercase().contains("xmlns=") {
        return svg.to_string();
    }
    if let Some(rest) = svg.get(4..) {
        if svg
            .get(..4)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("<svg"))
        {
            return format!("<svg xmlns=\"http://www.w3.org/2000/svg\"{rest}");
        }
    }
    svg.to_string()
}

fn strip_tag_blocks(text: &str, tag: &str) -> String {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut output = String::new();
    let mut search_from = 0;
    while let Some(start) = find_ci(text, &open, search_from) {
        output.push_str(&text[search_from..start]);
        if let Some(end) = find_ci(text, &close, start).map(|index| index + close.len()) {
            search_from = end;
        } else {
            return output;
        }
    }
    output.push_str(&text[search_from..]);
    output
}

fn strip_event_handlers(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    let chars: Vec<char> = text.chars().collect();
    let mut index = 0;
    while index < chars.len() {
        if chars[index].is_whitespace()
            && index + 2 < chars.len()
            && chars[index + 1].eq_ignore_ascii_case(&'o')
            && chars[index + 2].eq_ignore_ascii_case(&'n')
        {
            let mut cursor = index + 3;
            while cursor < chars.len() && chars[cursor].is_ascii_alphabetic() {
                cursor += 1;
            }
            while cursor < chars.len() && chars[cursor].is_whitespace() {
                cursor += 1;
            }
            if cursor < chars.len() && chars[cursor] == '=' {
                cursor += 1;
                while cursor < chars.len() && chars[cursor].is_whitespace() {
                    cursor += 1;
                }
                if cursor < chars.len() && (chars[cursor] == '"' || chars[cursor] == '\'') {
                    let quote = chars[cursor];
                    cursor += 1;
                    while cursor < chars.len() && chars[cursor] != quote {
                        cursor += 1;
                    }
                    if cursor < chars.len() {
                        cursor += 1;
                    }
                } else {
                    while cursor < chars.len()
                        && !chars[cursor].is_whitespace()
                        && chars[cursor] != '>'
                    {
                        cursor += 1;
                    }
                }
                index = cursor;
                continue;
            }
        }
        output.push(chars[index]);
        index += 1;
    }
    output
}

fn thinking_hidden(block: &Value) -> bool {
    block.get("hidden").and_then(|value| value.as_bool()) == Some(true)
        || block
            .get("thinking_hidden")
            .and_then(|value| value.as_bool())
            == Some(true)
}

fn collect_attachments(item: &Value) -> Vec<ImportedAttachment> {
    let mut attachments = Vec::new();
    for key in ["files", "attachments"] {
        let Some(files) = item.get(key).and_then(|value| value.as_array()) else {
            continue;
        };
        for file in files {
            let pointer = nonempty_str(file.get("file_uuid"))
                .or_else(|| nonempty_str(file.get("id")))
                .or_else(|| nonempty_str(file.get("file_name")))
                .unwrap_or("claude-file")
                .to_string();
            attachments.push(ImportedAttachment {
                pointer,
                source: "upload".to_string(),
                prompt: nonempty_str(file.get("file_name")).map(str::to_string),
                path: None,
            });
        }
    }
    attachments
}

fn parse_claude_timestamp(value: &Value) -> Option<f64> {
    let text = value.as_str()?;
    DateTime::parse_from_rfc3339(text)
        .ok()
        .map(|dt| dt.timestamp_micros() as f64 / 1_000_000.0)
}

fn nonempty_str(value: Option<&Value>) -> Option<&str> {
    value
        .and_then(|value| value.as_str())
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn fixture_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/claude-export")
    }

    #[test]
    fn parses_fixture_conversations() {
        let conversations = parse_claude_export(&fixture_dir()).expect("parse");
        assert_eq!(conversations.len(), 1);
        let conversation = &conversations[0];
        assert_eq!(conversation.title, "Fixture chat");
        assert_eq!(conversation.messages.len(), 2);
        assert_eq!(conversation.messages[0].role, "user");
        assert_eq!(conversation.messages[1].role, "assistant");
        assert!(conversation.messages[1]
            .content
            .contains("Hello from Claude"));
        assert!(conversation.messages[1].content.contains("Visible thought"));
        assert_eq!(conversation.messages[0].attachments.len(), 1);
        assert_eq!(
            conversation.messages[0].attachments[0].prompt.as_deref(),
            Some("notes.md")
        );
        assert!(conversation.messages[1].content.contains("```svg"));
        assert!(conversation.messages[1].content.contains("<svg"));
        assert!(conversation.messages[1]
            .content
            .contains("xmlns=\"http://www.w3.org/2000/svg\""));
        assert!(!conversation.messages[1].content.contains("<script"));
        assert!(!conversation.messages[1]
            .content
            .contains("This block is not supported on your current device yet."));
        let svg_at = conversation.messages[1].content.find("```svg").unwrap();
        let hello_at = conversation.messages[1]
            .content
            .find("Hello from Claude")
            .unwrap();
        assert!(hello_at < svg_at);
    }

    #[test]
    fn skips_hidden_decorative_svg() {
        let hidden =
            r#"<svg width="0" height="0" aria-hidden="true"><rect width="1" height="1"/></svg>"#;
        assert!(!is_previewable_svg(hidden));
        let drawing = r#"<svg viewBox="0 0 10 10"><rect width="10" height="10"/></svg>"#;
        assert!(is_previewable_svg(drawing));
        assert!(ensure_svg_xmlns(drawing).contains("xmlns=\"http://www.w3.org/2000/svg\""));
    }
}
