use crate::domain::models::{DataSource, ImportProgress};
use crate::domain::ports::{
    platform_display_path, ImportDetectResult, ImportGuide, ImportInput, ImportMethodGuide,
    ImportOptions, ImportPackage, ImportPreview, Importer, NormalizedImportResult,
};
use crate::error::AppResult;

use super::parse::parse_grokbot_dir;
use super::resolve::{default_grokbot_persistence_dir, resolve_grokbot_persistence};

#[derive(Debug, Default, Clone, Copy)]
pub struct GrokBotImporter;

impl GrokBotImporter {
    pub fn new() -> Self {
        Self
    }
}

impl Importer for GrokBotImporter {
    fn id(&self) -> &'static str {
        "grokbot"
    }

    fn display_name(&self) -> &'static str {
        "Grok Bot"
    }

    fn source(&self) -> DataSource {
        DataSource::GrokBot
    }

    fn version(&self) -> &'static str {
        "0.1.0"
    }

    fn import_guide(&self) -> ImportGuide {
        ImportGuide {
            importer_id: self.id().to_string(),
            source: self.source().as_str().to_string(),
            display_name: "Grok Bot".to_string(),
            description: "Grok Bot 桌面端本地会话".to_string(),
            support_status: "experimental".to_string(),
            support_summary: "本地 sand-client-persistence".to_string(),
            recognition_hint: "Chatilus 读取 sand-client-persistence 里的会话名单和 transcript.replicas，\
                               并重建文本、选项、表单和可在本机找到的图片。"
                .to_string(),
            methods: vec![ImportMethodGuide {
                id: "data_dir".to_string(),
                label: "选择 Grok Bot 数据目录".to_string(),
                kind: "directory".to_string(),
                dialog_title: "选择 Grok Bot 数据目录".to_string(),
                extensions: Vec::new(),
                hint: "选择 sand-client-persistence，或它的上一级 Grok Bot 应用数据目录。安装目录里没有会话。"
                    .to_string(),
                example_path: Some(platform_display_path(
                    r"%APPDATA%\Grok Bot\sand-client-persistence",
                    "~/Library/Application Support/Grok Bot/sand-client-persistence",
                    "~/.config/Grok Bot/sand-client-persistence",
                )),
                detected_default_path: None,
                detected_default_label: None,
            }],
        }
    }

    fn detect(&self, input: &ImportInput) -> AppResult<ImportDetectResult> {
        let matched = resolve_grokbot_persistence(&input.path).is_some();
        Ok(ImportDetectResult {
            matched,
            importer_id: self.id().to_string(),
            display_name: self.display_name().to_string(),
        })
    }

    fn preview(&self, input: &ImportInput) -> AppResult<ImportPreview> {
        let dir = resolve_grokbot_persistence(&input.path)
            .ok_or_else(|| format!("未找到 Grok Bot 会话数据: {}", input.path.display()))?;
        let conversations = parse_grokbot_dir(&dir)?;
        Ok(ImportPreview {
            importer_id: self.id().to_string(),
            display_name: self.display_name().to_string(),
            conversation_count: conversations.len(),
            shard_file_count: conversations.len(),
        })
    }

    fn import(
        &self,
        input: &ImportInput,
        options: &ImportOptions,
    ) -> AppResult<NormalizedImportResult> {
        let dir = resolve_grokbot_persistence(&input.path)
            .ok_or_else(|| format!("未找到 Grok Bot 会话数据: {}", input.path.display()))?;

        if let Some(callback) = &options.on_progress {
            callback(ImportProgress {
                phase: "parsing".to_string(),
                progress: 0.2,
                processed: 0,
                total: 1,
            });
        }

        let conversations = parse_grokbot_dir(&dir)?;
        let media_files = conversations
            .iter()
            .flat_map(|conversation| &conversation.messages)
            .flat_map(|message| &message.attachments)
            .filter(|attachment| attachment.path.is_some())
            .count();
        let total = conversations.len().max(1);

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
            source_path: dir.display().to_string(),
            files_processed: conversations.len(),
            media_files_indexed: media_files,
            package: ImportPackage { conversations },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::importers::grokbot::resolve::encode_base32;
    use std::fs;

    fn write_blob(dir: &std::path::Path, key: &str, body: &str) {
        let name = format!("{}.blob", encode_base32(key.as_bytes()));
        fs::write(dir.join(name), body).expect("write blob");
    }

    #[test]
    fn import_reads_roster_and_transcript() {
        let dir = std::env::temp_dir().join(format!(
            "chatlens-grokbot-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis()
        ));
        let persistence = dir.join("sand-client-persistence");
        fs::create_dir_all(&persistence).expect("mkdir");
        write_blob(
            &persistence,
            "sand.client.slice.account.local.roster.last-roster",
            r#"{"schemaVersion":1,"value":{"rows":[{"id":"conv-1","name":"Demo chat","title":"","path":"D:/work/demo","harness":"grok","createdAt":1700000000000,"updatedAt":1700000005000,"lastActivityAt":1700000005000}]}}"#,
        );
        write_blob(
            &persistence,
            "sand.client.slice.account.local.transcript.replicas.conv-1",
            r#"{"schemaVersion":1,"value":{"entries":[
                {"kind":"send-message","id":"g1","seq":1,"timestampMs":1700000000000,"requestId":"r1","message":{"type":"text","content":"你好！我是 New Bot。"}},
                {"kind":"send-message","id":"w1","seq":2,"timestampMs":1700000001000,"requestId":"r1","respondedValue":"查资料、写东西","message":{"type":"widget","widget":{"prompt":"你最想先从哪块开始？","options":[{"label":"查资料、写东西"}]}}},
                {"kind":"send-message","id":"g2","seq":3,"timestampMs":1700000002000,"requestId":"r1","message":{"type":"text","content":"好，查资料、写东西这块我来。"}},
                {"kind":"message","id":"u1","seq":4,"timestampMs":1700000003000,"requestId":"r2","role":"user","clientNonce":"n1","content":"给我做一份调研简报"},
                {"kind":"message","id":"agent","seq":5,"timestampMs":1700000004000,"requestId":"r3","role":"user","fromAgent":{"name":"Grok Bot"},"content":"spoken by the bot"},
                {"kind":"message","id":"a1","seq":6,"timestampMs":1700000005000,"requestId":"r4","role":"assistant","content":"done"}
            ]}}"#,
        );

        let importer = GrokBotImporter::new();
        assert!(
            importer
                .detect(&ImportInput {
                    path: persistence.clone(),
                })
                .unwrap()
                .matched
        );
        assert!(
            importer
                .detect(&ImportInput { path: dir.clone() })
                .unwrap()
                .matched
        );

        let result = importer
            .import(
                &ImportInput { path: dir.clone() },
                &ImportOptions::default(),
            )
            .expect("import");
        assert_eq!(result.source, DataSource::GrokBot);
        assert_eq!(result.package.conversations.len(), 1);
        let conversation = &result.package.conversations[0];
        assert_eq!(conversation.id, "conv-1");
        assert_eq!(conversation.title, "Demo chat");
        assert_eq!(conversation.model.as_deref(), Some("grok"));
        assert_eq!(conversation.messages.len(), 6);
        assert_eq!(conversation.messages[0].role, "assistant");
        assert!(conversation.messages[0].content.contains("New Bot"));
        assert_eq!(conversation.messages[1].role, "assistant");
        assert!(conversation.messages[1].content.contains("你最想先从哪块开始？"));
        assert!(conversation.messages[1]
            .content
            .contains("**Reply:** 查资料、写东西"));
        assert_eq!(conversation.messages[2].role, "assistant");
        assert!(conversation.messages[2]
            .content
            .contains("查资料、写东西这块我来"));
        assert_eq!(conversation.messages[3].role, "user");
        assert!(conversation.messages[3].content.contains("调研简报"));
        assert_eq!(conversation.messages[4].role, "assistant");
        assert!(conversation.messages[4].content.contains("spoken by the bot"));
        assert_eq!(conversation.messages[5].role, "assistant");
        assert_eq!(conversation.messages[5].content, "done");
        assert!(conversation
            .source_contexts
            .iter()
            .any(|context| context.context_type == "folder" && context.name == "demo"));

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn detects_local_grokbot_persistence_when_present() {
        let dir = default_grokbot_persistence_dir();
        if resolve_grokbot_persistence(&dir).is_none() {
            return;
        }
        let importer = GrokBotImporter::new();
        let result = importer.detect(&ImportInput { path: dir }).expect("detect");
        assert!(result.matched);
    }
}
