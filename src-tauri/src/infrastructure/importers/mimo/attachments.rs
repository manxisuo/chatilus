use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use base64::Engine;

use crate::domain::ports::ImportedAttachment;

pub fn materialize_data_url(
    data_url: &str,
    cache_root: &Path,
    session_id: &str,
    part_id: &str,
    role: &str,
) -> Option<ImportedAttachment> {
    let (mime, data) = parse_data_url(data_url)?;
    if !mime.starts_with("image/") {
        return None;
    }

    let extension = mime
        .split(';')
        .next()
        .unwrap_or(mime)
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
    part_id.hash(&mut hasher);
    data.hash(&mut hasher);
    let digest = format!("{:016x}", hasher.finish());

    let dir = cache_root.join(safe_id(session_id));
    std::fs::create_dir_all(&dir).ok()?;
    let path = dir.join(format!("{digest}.{extension}"));
    if !path.is_file() {
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(data)
            .ok()?;
        std::fs::write(&path, bytes).ok()?;
    }

    Some(attachment_for_path(path, role))
}

pub fn attachment_for_existing_file(path: &str, role: &str) -> Option<ImportedAttachment> {
    let trimmed = path.trim();
    if trimmed.is_empty() || trimmed.starts_with("data:") {
        return None;
    }
    let file = PathBuf::from(trimmed);
    if !file.is_file() {
        return None;
    }
    Some(attachment_for_path(file, role))
}

fn attachment_for_path(path: PathBuf, role: &str) -> ImportedAttachment {
    let source = if role == "user" {
        "upload"
    } else {
        "generated"
    };
    let display = path.display().to_string();
    ImportedAttachment {
        pointer: display.clone(),
        source: source.to_string(),
        prompt: None,
        path: Some(display),
    }
}

fn parse_data_url(data_url: &str) -> Option<(&str, &str)> {
    let rest = data_url.trim().strip_prefix("data:")?;
    let (meta, data) = rest.split_once(',')?;
    if data.is_empty() || !meta.contains(";base64") {
        return None;
    }
    let mime = meta.split(";base64").next()?.trim();
    if mime.is_empty() {
        return None;
    }
    Some((mime, data))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn materializes_png_data_url() {
        let png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
        let data_url = format!("data:image/png;base64,{png}");
        let dir = std::env::temp_dir().join(format!(
            "chatlens-mimo-cache-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis()
        ));
        let attachment = materialize_data_url(&data_url, &dir, "ses_desktop", "part-1", "user")
            .expect("materialize");
        let path = attachment.path.expect("path");
        assert!(std::path::Path::new(&path).is_file());
        assert_eq!(attachment.source, "upload");
        let _ = std::fs::remove_dir_all(dir);
    }
}
