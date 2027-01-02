use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

pub fn is_claude_export(export_dir: &Path) -> bool {
    let conversations = export_dir.join("conversations.json");
    conversations.is_file() && is_claude_conversations_json(&conversations)
}

pub fn is_claude_conversations_json(path: &Path) -> bool {
    let Ok(raw) = fs::read_to_string(path) else {
        return false;
    };
    let Ok(items) = serde_json::from_str::<Vec<Value>>(&raw) else {
        return false;
    };
    items.iter().any(is_claude_conversation_item)
}

pub fn is_claude_conversation_item(item: &Value) -> bool {
    let has_uuid = item
        .get("uuid")
        .and_then(|value| value.as_str())
        .is_some_and(|value| !value.is_empty());
    let has_messages = item
        .get("chat_messages")
        .and_then(|value| value.as_array())
        .is_some_and(|messages| {
            messages.iter().any(|message| {
                matches!(
                    message.get("sender").and_then(|value| value.as_str()),
                    Some("human" | "assistant")
                ) && message
                    .get("uuid")
                    .and_then(|value| value.as_str())
                    .is_some_and(|value| !value.is_empty())
            })
        });

    has_uuid && has_messages && item.get("mapping").is_none() && item.get("current_node").is_none()
}

pub fn resolve_claude_export_root(path: &Path) -> Option<PathBuf> {
    if path.is_file() {
        return None;
    }
    if path.is_dir() && is_claude_export(path) {
        return Some(path.to_path_buf());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn fixture_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/claude-export")
    }

    #[test]
    fn detects_claude_fixture() {
        assert!(is_claude_export(&fixture_dir()));
        assert_eq!(
            resolve_claude_export_root(&fixture_dir()),
            Some(fixture_dir())
        );
    }

    #[test]
    fn rejects_chatgpt_fixture() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/chatgpt-export");
        assert!(!is_claude_export(&dir));
    }
}
