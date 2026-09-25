use crate::error::AppResult;
use crate::domain::models::{DataSource, ImportProgress};
use crate::domain::ports::{
    ImportDetectResult, ImportGuide, ImportInput, ImportMethodGuide, ImportOptions, ImportPackage,
    ImportPreview, Importer, NormalizedImportResult, platform_display_path,
};

use super::db::{list_sessions, open_opencode_db};
use super::parse::session_to_conversation;
use super::resolve::{
    default_opencode_data_dir, is_opencode_db, resolve_opencode_data_dir, resolve_opencode_db,
};

#[derive(Debug, Default, Clone, Copy)]
pub struct OpenCodeImporter;

impl OpenCodeImporter {
    pub fn new() -> Self {
        Self
    }
}

impl Importer for OpenCodeImporter {
    fn id(&self) -> &'static str {
        "opencode"
    }

    fn display_name(&self) -> &'static str {
        "OpenCode Local Data"
    }

    fn source(&self) -> DataSource {
        DataSource::OpenCode
    }

    fn version(&self) -> &'static str {
        "0.1.0"
    }

    fn import_guide(&self) -> ImportGuide {
        ImportGuide {
            importer_id: self.id().to_string(),
            source: self.source().as_str().to_string(),
            display_name: "OpenCode".to_string(),
            description: "OpenCode CLI 本地会话数据库".to_string(),
            support_status: "experimental".to_string(),
            support_summary: "本地 ~/.local/share/opencode".to_string(),
            recognition_hint: "Chatilus 会读取 opencode.db 中的 session / message / part 表，\
                               并重建文本、推理与工具调用内容。\
                               可通过 OPENCODE_DB 或 XDG_DATA_HOME 覆盖默认路径。"
                .to_string(),
            methods: vec![
                ImportMethodGuide {
                    id: "data_dir".to_string(),
                    label: "选择 OpenCode 数据目录".to_string(),
                    kind: "directory".to_string(),
                    dialog_title: "选择 OpenCode 数据目录".to_string(),
                    extensions: Vec::new(),
                    hint: "选择含 opencode.db 的数据目录（默认同 XDG 数据目录下的 opencode）。"
                        .to_string(),
                    example_path: Some(platform_display_path(
                        r"%USERPROFILE%\.local\share\opencode",
                        "~/.local/share/opencode",
                        "~/.local/share/opencode",
                    )),
                    detected_default_path: None,
                    detected_default_label: None,
                },
                ImportMethodGuide {
                    id: "db_file".to_string(),
                    label: "选择 opencode.db 文件".to_string(),
                    kind: "file".to_string(),
                    dialog_title: "选择 OpenCode 数据库".to_string(),
                    extensions: vec!["db".to_string(), "sqlite".to_string()],
                    hint: "直接选择 opencode.db（或 OPENCODE_DB 指向的数据库文件）。".to_string(),
                    example_path: Some(platform_display_path(
                        r"%USERPROFILE%\.local\share\opencode\opencode.db",
                        "~/.local/share/opencode/opencode.db",
                        "~/.local/share/opencode/opencode.db",
                    )),
                    detected_default_path: None,
                    detected_default_label: None,
                },
            ],
        }
    }

    fn detect(&self, input: &ImportInput) -> AppResult<ImportDetectResult> {
        let matched = resolve_opencode_db(&input.path).is_some();
        Ok(ImportDetectResult {
            matched,
            importer_id: self.id().to_string(),
            display_name: self.display_name().to_string(),
        })
    }

    fn preview(&self, input: &ImportInput) -> AppResult<ImportPreview> {
        let (conn, _) = open_opencode_db(&input.path)?;
        let sessions = list_sessions(&conn)?;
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
        let (conn, db_path) = open_opencode_db(&input.path)?;
        let data_dir = resolve_opencode_data_dir(&input.path)
            .or_else(|| db_path.parent().map(std::path::Path::to_path_buf))
            .unwrap_or_else(|| db_path.clone());
        let sessions = list_sessions(&conn)?;
        let total = sessions.len().max(1);
        let mut conversations = Vec::new();

        for (index, session) in sessions.iter().enumerate() {
            if let Some(conversation) = session_to_conversation(&conn, session)? {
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
            media_files_indexed: 0,
            package: ImportPackage { conversations },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn sample_opencode_dir() -> PathBuf {
        if let Ok(db) = std::env::var("OPENCODE_DB") {
            let path = PathBuf::from(db);
            if path.is_file() {
                return path
                    .parent()
                    .map(std::path::Path::to_path_buf)
                    .unwrap_or(path);
            }
            return path;
        }
        default_opencode_data_dir()
    }

    #[test]
    fn detect_matches_opencode_data_dir() {
        let dir = sample_opencode_dir();
        if resolve_opencode_db(&dir).is_none() {
            return;
        }

        let importer = OpenCodeImporter::new();
        let result = importer
            .detect(&ImportInput { path: dir })
            .expect("detect");
        assert!(result.matched);
        assert_eq!(result.importer_id, "opencode");
    }

    #[test]
    fn detect_matches_opencode_db_file() {
        let dir = sample_opencode_dir();
        let Some(db) = resolve_opencode_db(&dir) else {
            return;
        };
        assert!(is_opencode_db(&db));

        let importer = OpenCodeImporter::new();
        let result = importer
            .detect(&ImportInput { path: db })
            .expect("detect");
        assert!(result.matched);
    }

    #[test]
    fn import_reads_local_opencode_data() {
        let dir = sample_opencode_dir();
        if resolve_opencode_db(&dir).is_none() {
            return;
        }

        let importer = OpenCodeImporter::new();
        let result = importer
            .import(&ImportInput { path: dir }, &ImportOptions::default())
            .expect("import");

        assert_eq!(result.source, DataSource::OpenCode);
        assert!(!result.package.conversations.is_empty());
        assert!(result
            .package
            .conversations
            .iter()
            .any(|conversation| !conversation.messages.is_empty()));
        assert!(result
            .package
            .conversations
            .iter()
            .flat_map(|conversation| &conversation.messages)
            .any(|message| !message.content.trim().is_empty()));
    }
}
