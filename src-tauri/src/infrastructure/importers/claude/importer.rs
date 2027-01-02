use crate::error::AppResult;

use crate::domain::models::{DataSource, ImportProgress};
use crate::domain::ports::{
    ImportDetectResult, ImportGuide, ImportInput, ImportMethodGuide, ImportOptions, ImportPackage,
    ImportPreview, Importer, NormalizedImportResult,
};
use crate::infrastructure::attachments::resolve_imported_attachments;
use crate::infrastructure::media::MediaIndex;

use super::detect::resolve_claude_export_root;
use super::parse::parse_claude_export;

#[derive(Debug, Default, Clone, Copy)]
pub struct ClaudeImporter;

impl ClaudeImporter {
    pub fn new() -> Self {
        Self
    }
}

impl Importer for ClaudeImporter {
    fn id(&self) -> &'static str {
        "claude"
    }

    fn display_name(&self) -> &'static str {
        "Claude Export"
    }

    fn source(&self) -> DataSource {
        DataSource::Claude
    }

    fn version(&self) -> &'static str {
        "0.1.0"
    }

    fn import_guide(&self) -> ImportGuide {
        ImportGuide {
            importer_id: self.id().to_string(),
            source: self.source().as_str().to_string(),
            display_name: "Claude".to_string(),
            description: "Claude 官方数据导出（Settings → Privacy → Export data）".to_string(),
            support_status: "experimental".to_string(),
            support_summary: "ZIP / 解压目录".to_string(),
            recognition_hint: "Chatilus 会读取 conversations.json 中的 chat_messages，\
                               并识别 human / assistant 消息。官方导出通常是多个 ZIP，可直接选择下载目录。"
                .to_string(),
            methods: vec![
                ImportMethodGuide {
                    id: "directory".to_string(),
                    label: "选择 Claude 导出目录".to_string(),
                    kind: "directory".to_string(),
                    dialog_title: "选择 Claude 导出目录".to_string(),
                    extensions: Vec::new(),
                    hint: "选择包含 conversations-000.zip 等文件的下载目录，或解压后含 conversations.json 的文件夹。"
                        .to_string(),
                    example_path: None,
                    detected_default_path: None,
                    detected_default_label: None,
                },
                ImportMethodGuide {
                    id: "zip".to_string(),
                    label: "选择 conversations ZIP".to_string(),
                    kind: "file".to_string(),
                    dialog_title: "选择 Claude conversations ZIP".to_string(),
                    extensions: vec!["zip".to_string()],
                    hint: "可直接选择 conversations-000.zip。若下载目录里有多个 ZIP，优先选择整个目录。"
                        .to_string(),
                    example_path: None,
                    detected_default_path: None,
                    detected_default_label: None,
                },
            ],
        }
    }

    fn detect(&self, input: &ImportInput) -> AppResult<ImportDetectResult> {
        let matched = resolve_claude_export_root(&input.path).is_some();
        Ok(ImportDetectResult {
            matched,
            importer_id: self.id().to_string(),
            display_name: self.display_name().to_string(),
        })
    }

    fn preview(&self, input: &ImportInput) -> AppResult<ImportPreview> {
        let export_root = resolve_claude_export_root(&input.path)
            .ok_or_else(|| format!("未找到 Claude 导出数据: {}", input.path.display()))?;
        let conversations = parse_claude_export(&export_root)?;
        Ok(ImportPreview {
            importer_id: self.id().to_string(),
            display_name: self.display_name().to_string(),
            conversation_count: conversations.len(),
            shard_file_count: 1,
        })
    }

    fn import(
        &self,
        input: &ImportInput,
        options: &ImportOptions,
    ) -> AppResult<NormalizedImportResult> {
        let export_root = resolve_claude_export_root(&input.path)
            .ok_or_else(|| format!("未找到 Claude 导出数据: {}", input.path.display()))?;

        if let Some(callback) = &options.on_progress {
            callback(ImportProgress {
                phase: "parsing".to_string(),
                progress: 0.2,
                processed: 0,
                total: 1,
            });
        }

        let media_index = MediaIndex::build(&export_root);
        let mut conversations = parse_claude_export(&export_root)?;
        for conversation in &mut conversations {
            for message in &mut conversation.messages {
                message.attachments = resolve_imported_attachments(
                    &message.attachments,
                    &message.role,
                    &media_index,
                );
            }
        }

        let total = conversations.len().max(1);
        if let Some(callback) = &options.on_progress {
            callback(ImportProgress {
                phase: "importing".to_string(),
                progress: 0.8,
                processed: total,
                total,
            });
        }

        Ok(NormalizedImportResult {
            source: self.source(),
            source_path: export_root.display().to_string(),
            files_processed: 1,
            media_files_indexed: media_index.len(),
            package: ImportPackage { conversations },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn fixture_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/claude-export")
    }

    fn sample_export_dir() -> PathBuf {
        PathBuf::from(r"D:\Dev\LLM导出数据\Claude")
    }

    #[test]
    fn detect_matches_claude_fixture() {
        let importer = ClaudeImporter::new();
        let result = importer
            .detect(&ImportInput {
                path: fixture_dir(),
            })
            .expect("detect");
        assert!(result.matched);
        assert_eq!(result.importer_id, "claude");
    }

    #[test]
    fn import_reads_claude_fixture() {
        let importer = ClaudeImporter::new();
        let result = importer
            .import(
                &ImportInput {
                    path: fixture_dir(),
                },
                &ImportOptions::default(),
            )
            .expect("import");
        assert_eq!(result.source, DataSource::Claude);
        assert_eq!(result.package.conversations.len(), 1);
        assert_eq!(result.package.conversations[0].messages.len(), 2);
    }

    #[test]
    fn import_reads_local_claude_zip_directory_after_extract() {
        let dir = sample_export_dir();
        if !dir.is_dir() {
            return;
        }

        let extracted = dir.join("conversations-000");
        let root = if extracted.join("conversations.json").is_file() {
            extracted
        } else if dir.join("conversations.json").is_file() {
            dir
        } else {
            return;
        };

        let importer = ClaudeImporter::new();
        let result = importer
            .import(
                &ImportInput { path: root },
                &ImportOptions::default(),
            )
            .expect("import");
        assert!(!result.package.conversations.is_empty());
        assert!(result
            .package
            .conversations
            .iter()
            .any(|conversation| conversation.messages.len() >= 2));
        assert!(result.package.conversations.iter().any(|conversation| {
            conversation
                .messages
                .iter()
                .any(|message| message.content.contains("```svg"))
        }));
        assert!(result.package.conversations.iter().all(|conversation| {
            conversation.messages.iter().all(|message| {
                !message
                    .content
                    .contains("This block is not supported on your current device yet.")
            })
        }));
    }
}
