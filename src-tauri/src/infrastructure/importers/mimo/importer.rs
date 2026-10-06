use crate::domain::models::{DataSource, ImportProgress};
use crate::domain::ports::{
    platform_display_path, ImportDetectResult, ImportGuide, ImportInput, ImportMethodGuide,
    ImportOptions, ImportPackage, ImportPreview, Importer, NormalizedImportResult,
};
use crate::error::AppResult;

use super::db::{list_desktop_sessions, open_mimo_db};
use super::parse::session_to_conversation;
use super::resolve::{default_mimo_data_dir, resolve_mimo_db};

#[derive(Debug, Default, Clone, Copy)]
pub struct MimoImporter;

impl MimoImporter {
    pub fn new() -> Self {
        Self
    }
}

impl Importer for MimoImporter {
    fn id(&self) -> &'static str {
        "mimo"
    }

    fn display_name(&self) -> &'static str {
        "MiMo Desktop"
    }

    fn source(&self) -> DataSource {
        DataSource::Mimo
    }

    fn version(&self) -> &'static str {
        "0.1.0"
    }

    fn import_guide(&self) -> ImportGuide {
        ImportGuide {
            importer_id: self.id().to_string(),
            source: self.source().as_str().to_string(),
            display_name: "MiMo Desktop".to_string(),
            description: "Xiaomi MiMo Desktop 本地会话".to_string(),
            support_status: "experimental".to_string(),
            support_summary: "本地 mimocode.db".to_string(),
            recognition_hint: "Chatilus 读取 mimocode.db 的 session / message / part，\
                               只导入 version 以 desktop- 开头的桌面端会话，\
                               并重建文本、推理、工具调用、补丁和图片附件。\
                               可通过 MIMOCODE_HOME 或 XDG_DATA_HOME 覆盖默认路径。"
                .to_string(),
            methods: vec![
                ImportMethodGuide {
                    id: "data_dir".to_string(),
                    label: "选择 MiMo 数据目录".to_string(),
                    kind: "directory".to_string(),
                    dialog_title: "选择 MiMo 数据目录".to_string(),
                    extensions: Vec::new(),
                    hint: "选择含 mimocode.db 的目录（默认在用户目录 .local/share/mimocode）。"
                        .to_string(),
                    example_path: Some(platform_display_path(
                        r"%USERPROFILE%\.local\share\mimocode",
                        "~/.local/share/mimocode",
                        "~/.local/share/mimocode",
                    )),
                    detected_default_path: None,
                    detected_default_label: None,
                },
                ImportMethodGuide {
                    id: "db_file".to_string(),
                    label: "选择 mimocode.db 文件".to_string(),
                    kind: "file".to_string(),
                    dialog_title: "选择 MiMo 数据库".to_string(),
                    extensions: vec!["db".to_string(), "sqlite".to_string()],
                    hint: "直接选择 mimocode.db。只会导入桌面端会话。".to_string(),
                    example_path: Some(platform_display_path(
                        r"%USERPROFILE%\.local\share\mimocode\mimocode.db",
                        "~/.local/share/mimocode/mimocode.db",
                        "~/.local/share/mimocode/mimocode.db",
                    )),
                    detected_default_path: None,
                    detected_default_label: None,
                },
            ],
        }
    }

    fn detect(&self, input: &ImportInput) -> AppResult<ImportDetectResult> {
        let matched = resolve_mimo_db(&input.path).is_some();
        Ok(ImportDetectResult {
            matched,
            importer_id: self.id().to_string(),
            display_name: self.display_name().to_string(),
        })
    }

    fn preview(&self, input: &ImportInput) -> AppResult<ImportPreview> {
        let (conn, _) = open_mimo_db(&input.path)?;
        let sessions = list_desktop_sessions(&conn)?;
        Ok(ImportPreview {
            importer_id: self.id().to_string(),
            display_name: self.display_name().to_string(),
            conversation_count: sessions.len(),
            shard_file_count: sessions.len(),
        })
    }

    fn import(
        &self,
        input: &ImportInput,
        options: &ImportOptions,
    ) -> AppResult<NormalizedImportResult> {
        let (conn, db_path) = open_mimo_db(&input.path)?;
        let data_dir = db_path
            .parent()
            .map(std::path::Path::to_path_buf)
            .unwrap_or_else(|| db_path.clone());
        let cache_root = data_dir.join(".chatlens-extracted");
        let sessions = list_desktop_sessions(&conn)?;
        let total = sessions.len().max(1);
        let mut conversations = Vec::new();
        let mut media_files = 0usize;

        for (index, session) in sessions.iter().enumerate() {
            if let Some(conversation) = session_to_conversation(&conn, session, &cache_root)? {
                media_files += conversation
                    .messages
                    .iter()
                    .flat_map(|message| &message.attachments)
                    .filter(|attachment| attachment.path.is_some())
                    .count();
                conversations.push(conversation);
            }
            if let Some(callback) = &options.on_progress {
                callback(ImportProgress {
                    phase: "parsing".to_string(),
                    progress: 0.2 + ((index + 1) as f64 / total as f64) * 0.6,
                    processed: index + 1,
                    total,
                });
            }
        }

        if let Some(callback) = &options.on_progress {
            callback(ImportProgress {
                phase: "parsing".to_string(),
                progress: 0.85,
                processed: total,
                total,
            });
        }

        Ok(NormalizedImportResult {
            source: self.source(),
            source_path: data_dir.display().to_string(),
            files_processed: sessions.len(),
            media_files_indexed: media_files,
            package: ImportPackage { conversations },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;
    use std::fs;

    fn write_fixture_db(path: &std::path::Path) {
        let conn = Connection::open(path).expect("open fixture");
        conn.execute_batch(
            "
            CREATE TABLE session (
              id TEXT PRIMARY KEY,
              project_id TEXT NOT NULL,
              directory TEXT NOT NULL,
              title TEXT NOT NULL,
              version TEXT NOT NULL,
              time_created INTEGER NOT NULL,
              time_updated INTEGER NOT NULL
            );
            CREATE TABLE message (
              id TEXT PRIMARY KEY,
              session_id TEXT NOT NULL,
              time_created INTEGER NOT NULL,
              data TEXT NOT NULL
            );
            CREATE TABLE part (
              id TEXT PRIMARY KEY,
              message_id TEXT NOT NULL,
              session_id TEXT NOT NULL,
              time_created INTEGER NOT NULL,
              data TEXT NOT NULL
            );
            ",
        )
        .expect("schema");

        conn.execute(
            "INSERT INTO session (id, project_id, directory, title, version, time_created, time_updated)
             VALUES ('ses_desktop', 'proj', 'D:/work/demo', 'Desktop chat', 'desktop-abc', 1700000000000, 1700000005000)",
            [],
        )
        .expect("desktop session");
        conn.execute(
            "INSERT INTO session (id, project_id, directory, title, version, time_created, time_updated)
             VALUES ('ses_cli', 'proj', 'D:/work/demo', 'CLI chat', '0.1.14', 1700000000000, 1700000005000)",
            [],
        )
        .expect("cli session");
        conn.execute(
            "INSERT INTO message (id, session_id, time_created, data) VALUES
             ('msg_user', 'ses_desktop', 1700000000000, '{\"role\":\"user\",\"agent\":\"build\",\"model\":{\"providerID\":\"xiaomi\",\"modelID\":\"mimo-v2-pro\"}}'),
             ('msg_ai', 'ses_desktop', 1700000001000, '{\"role\":\"assistant\",\"providerID\":\"xiaomi\",\"modelID\":\"mimo-v2-pro\"}'),
             ('msg_cli', 'ses_cli', 1700000000000, '{\"role\":\"user\"}')",
            [],
        )
        .expect("messages");
        conn.execute(
            "INSERT INTO part (id, message_id, session_id, time_created, data) VALUES
             ('part_user', 'msg_user', 'ses_desktop', 1700000000000, '{\"type\":\"text\",\"text\":\"hello desktop\"}'),
             ('part_ai', 'msg_ai', 'ses_desktop', 1700000001000, '{\"type\":\"text\",\"text\":\"reply\"}'),
             ('part_cli', 'msg_cli', 'ses_cli', 1700000000000, '{\"type\":\"text\",\"text\":\"cli only\"}')",
            [],
        )
        .expect("parts");
    }

    #[test]
    fn import_keeps_desktop_sessions_and_skips_cli() {
        let dir = std::env::temp_dir().join(format!(
            "chatlens-mimo-import-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis()
        ));
        fs::create_dir_all(&dir).expect("mkdir");
        let db = dir.join("mimocode.db");
        write_fixture_db(&db);

        let importer = MimoImporter::new();
        let detected = importer
            .detect(&ImportInput { path: dir.clone() })
            .expect("detect");
        assert!(detected.matched);
        assert_eq!(detected.importer_id, "mimo");

        let preview = importer
            .preview(&ImportInput { path: db.clone() })
            .expect("preview");
        assert_eq!(preview.conversation_count, 1);

        let result = importer
            .import(
                &ImportInput { path: dir.clone() },
                &ImportOptions::default(),
            )
            .expect("import");
        assert_eq!(result.source, DataSource::Mimo);
        assert_eq!(result.package.conversations.len(), 1);
        let conversation = &result.package.conversations[0];
        assert_eq!(conversation.id, "ses_desktop");
        assert_eq!(conversation.title, "Desktop chat");
        assert_eq!(conversation.model.as_deref(), Some("xiaomi/mimo-v2-pro"));
        assert_eq!(conversation.messages.len(), 2);
        assert!(conversation.messages[0].content.contains("hello desktop"));
        assert!(conversation
            .source_contexts
            .iter()
            .any(|context| context.context_type == "folder" && context.name == "demo"));
        assert!(conversation
            .source_contexts
            .iter()
            .any(|context| context.context_type == "agent" && context.name == "build"));

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn default_data_dir_detects_local_desktop_db_when_present() {
        let dir = default_mimo_data_dir();
        if resolve_mimo_db(&dir).is_none() {
            return;
        }
        let importer = MimoImporter::new();
        let result = importer.detect(&ImportInput { path: dir }).expect("detect");
        assert!(result.matched);
    }
}
