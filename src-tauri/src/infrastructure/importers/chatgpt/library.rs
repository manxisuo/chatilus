use std::collections::{HashMap, HashSet};
use std::path::Path;

use chrono::DateTime;
use serde_json::{json, Value};

use crate::domain::ports::{ImportedAttachment, ImportedConversation, ImportedMessage};
use crate::infrastructure::media::normalize_file_key;
use crate::infrastructure::path_guard::dat_image_mime;

fn field<'a>(row: &'a Value, key: &str) -> Option<&'a str> {
    row.get(key)?
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

/// 新版导出会省略生成图片的工具消息。仅补充有实际文件的记录，
/// 缺少文件时不制造空消息，也不覆盖已有的历史附件。
pub(super) fn attach_generated_images(root: &Path, conversations: &mut [ImportedConversation]) {
    let Ok(file) = std::fs::read(root.join("library_files.json")) else {
        return;
    };
    let Ok(rows) = serde_json::from_slice::<Vec<Value>>(&file) else {
        return;
    };
    let mut by_thread: HashMap<&str, Vec<&Value>> = HashMap::new();
    for row in &rows {
        if field(row, "image_gen_generation_id").is_none() {
            continue;
        }
        if let Some(thread) = field(row, "origination_thread_id") {
            by_thread.entry(thread).or_default().push(row);
        }
    }

    for conversation in conversations {
        let Some(images) = by_thread.get(conversation.id.as_str()) else {
            continue;
        };
        let mut seen: HashSet<_> = conversation
            .messages
            .iter()
            .flat_map(|m| &m.attachments)
            .filter(|a| a.source == "generated")
            .map(|a| normalize_file_key(&a.pointer))
            .collect();
        let mut positions: HashMap<_, _> = conversation
            .messages
            .iter()
            .enumerate()
            .map(|(i, m)| (m.id.clone(), i))
            .collect();
        let original_len = conversation.messages.len();

        for row in images {
            let Some(id) = field(row, "file_id") else {
                continue;
            };
            // 只允许导出根目录下的精确文件名，不按前缀猜测或接受任意路径。
            if !id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
                || seen.contains(id)
            {
                continue;
            }
            let path = root.join(format!("{id}.dat"));
            if !path.symlink_metadata().is_ok_and(|m| m.is_file())
                || dat_image_mime(&path).is_none()
            {
                continue;
            }
            seen.insert(id.to_owned());
            let message_id = field(row, "origination_message_id")
                .map(str::to_owned)
                .unwrap_or_else(|| format!("library-image-{id}"));
            let time = field(row, "file_upload_time")
                .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
                .map(|dt| dt.timestamp_micros() as f64 / 1_000_000.0);
            let index = *positions.entry(message_id.clone()).or_insert_with(|| {
                let i = conversation.messages.len();
                conversation.messages.push(ImportedMessage {
                    id: message_id,
                    role: "tool".into(),
                    content: String::new(),
                    create_time: time
                        .or(conversation.update_time)
                        .or(conversation.create_time),
                    raw_json: String::new(),
                    attachments: Vec::new(),
                });
                i
            });
            let message = &mut conversation.messages[index];
            if index >= original_len && !message.attachments.is_empty() {
                if let Some(t) = time {
                    message.create_time = Some(message.create_time.map_or(t, |old| old.min(t)));
                }
            }
            message.attachments.push(ImportedAttachment {
                pointer: id.to_owned(),
                source: "generated".into(),
                prompt: None,
                path: Some(path.display().to_string()),
            });
        }
        for message in &mut conversation.messages[original_len..] {
            let parts: Vec<_> = message
                .attachments
                .iter()
                .map(|a| {
                    json!({
                        "content_type": "image_asset_pointer",
                        "asset_pointer": a.pointer,
                    })
                })
                .collect();
            message.raw_json = json!({
                "id": message.id, "author": {"role": "tool"},
                "content": {"content_type": "multimodal_text", "parts": parts},
                "create_time": message.create_time,
                "metadata": {"source": "library_files.json"}
            })
            .to_string();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::import_export_dir;
    use crate::infrastructure::db::Database;
    use crate::infrastructure::path_guard::resolve_readable_image;
    use std::fs;

    #[test]
    fn merges_library_with_legacy_and_keeps_history_on_reimport() {
        let root = std::env::temp_dir().join(format!("chatilus-library-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let mut db = Database::open(Path::new(":memory:")).unwrap();
        let conversations = root.join("conversations.json");
        let legacy = json!([{
            "id":"thread", "title":"test", "current_node":"m",
            "mapping":{"m":{"message":{"id":"legacy", "author":{"role":"tool"},
                "content":{"content_type":"multimodal_text","parts":[
                    "historical text",
                    {"content_type":"image_asset_pointer","asset_pointer":"file-service://file-old"}
                ]}, "create_time":1}}}
        }]);
        fs::write(&conversations, legacy.to_string()).unwrap();
        fs::write(root.join("file-old.png"), b"\x89PNG\r\n\x1a\n").unwrap();
        import_export_dir(&mut db, &root).unwrap();
        assert_eq!(db.stats().unwrap().generated_image_count, 1);

        let fixture =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/chatgpt-export-v1");
        fs::copy(
            fixture.join("export_manifest.json"),
            root.join("export_manifest.json"),
        )
        .unwrap();
        let text = fs::read_to_string(fixture.join("conversations.json")).unwrap();
        fs::write(&conversations, text.replace("conv-v1-fixture-1", "thread")).unwrap();
        let png = root.join("file_a.dat");
        let gif = root.join("file_b.dat");
        let other = root.join("file_other.dat");
        fs::write(&png, b"\x89PNG\r\n\x1a\n").unwrap();
        fs::write(&gif, b"GIF89a").unwrap();
        fs::write(&other, b"GIF89a").unwrap();
        fs::write(root.join("file-bad.dat"), b"not an image").unwrap();
        let row = |id: &str| {
            json!({
                "file_id":id, "origination_thread_id":"thread", "origination_message_id":"shared",
                "image_gen_generation_id":"gen", "library_artifact_type":"image",
                "file_upload_time":"2024-06-24T12:00:00.500+08:00"
            })
        };
        let library = root.join("library_files.json");
        let rows = json!([row("file_a"), row("file_a"), row("file_b"), row("file-bad"),
            row("file-missing"), row("../file_a"), null,
            {"file_id":"file_other","origination_thread_id":"thread","image_gen_generation_id":null}]);
        fs::write(&library, rows.to_string()).unwrap();
        for _ in 0..2 {
            import_export_dir(&mut db, &root).unwrap();
            assert_eq!(db.stats().unwrap().generated_image_count, 3);
        }
        let (count, time): (i64, f64) = db.conn.query_row(
            "SELECT COUNT(*), MIN(created_at) FROM assets WHERE message_id='chatgpt::thread::shared'",
            [], |r| Ok((r.get(0)?,r.get(1)?))).unwrap();
        assert_eq!((count, time), (2, 1719201600.5));
        let read = |p: &Path| resolve_readable_image(&db, &root, p.to_str().unwrap());
        assert!(read(&png).is_ok() && read(&gif).is_ok());
        assert!(read(&other).is_err());
        fs::write(&gif, b"not an image").unwrap();
        assert!(read(&gif).is_err());
        let mut same_message = row("file_other");
        same_message["origination_message_id"] = json!("legacy");
        fs::write(&library, json!([same_message]).to_string()).unwrap();
        import_export_dir(&mut db, &root).unwrap();
        let original: String = db
            .conn
            .query_row(
                "SELECT content FROM messages WHERE id='chatgpt::thread::legacy'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(original, "historical text");
        fs::write(&library, b"invalid").unwrap();
        import_export_dir(&mut db, &root).unwrap();
        assert_eq!(db.stats().unwrap().generated_image_count, 4);
        fs::remove_dir_all(root).unwrap();
    }
}
