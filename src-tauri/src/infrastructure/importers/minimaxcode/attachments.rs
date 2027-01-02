use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use base64::Engine;

use crate::domain::ports::ImportedAttachment;

pub fn materialize_image_part(
    data: &str,
    mime: &str,
    cache_root: &Path,
    session_id: &str,
    message_id: &str,
    index: usize,
    role: &str,
) -> Option<ImportedAttachment> {
    let mime = mime.trim();
    if !mime.starts_with("image/") {
        return None;
    }
    let payload = data
        .trim()
        .strip_prefix("data:")
        .and_then(|rest| rest.split_once(',').map(|(_, data)| data))
        .unwrap_or(data.trim());
    if payload.is_empty() {
        return None;
    }

    let extension = mime
        .strip_prefix("image/")
        .map(|value| match value {
            "jpeg" => "jpg",
            "svg+xml" => "svg",
            other => other,
        })
        .filter(|value| !value.is_empty() && value.chars().all(|ch| ch.is_ascii_alphanumeric()))
        .unwrap_or("png");

    let mut hasher = DefaultHasher::new();
    session_id.hash(&mut hasher);
    message_id.hash(&mut hasher);
    index.hash(&mut hasher);
    payload.hash(&mut hasher);
    let digest = format!("{:016x}", hasher.finish());

    let dir = cache_root.join(safe_id(session_id));
    std::fs::create_dir_all(&dir).ok()?;
    let path = dir.join(format!("{digest}.{extension}"));
    if !path.is_file() {
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(payload)
            .or_else(|_| base64::engine::general_purpose::STANDARD_NO_PAD.decode(payload))
            .ok()?;
        std::fs::write(&path, bytes).ok()?;
    }

    Some(attachment_for_path(path, role))
}

fn attachment_for_path(path: PathBuf, role: &str) -> ImportedAttachment {
    let source = if role == "user" { "upload" } else { "generated" };
    let display = path.display().to_string();
    ImportedAttachment {
        pointer: display.clone(),
        source: source.to_string(),
        prompt: None,
        path: Some(display),
    }
}

fn safe_id(id: &str) -> String {
    let cleaned: String = id
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
                ch
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "session".to_string()
    } else {
        cleaned
    }
}
