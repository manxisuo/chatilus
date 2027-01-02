use crate::domain::models::{DataSource, ImportProgress};
use crate::domain::ports::{
    platform_display_path, ImportDetectResult, ImportGuide, ImportInput, ImportMethodGuide,
    ImportOptions, ImportPackage, ImportPreview, Importer, NormalizedImportResult,
};
use crate::error::AppResult;

use super::parse::parse_minimax_home;
use super::resolve::{default_minimax_data_dir, resolve_minimax_home};

#[derive(Debug, Default, Clone, Copy)]
pub struct MiniMaxCodeImporter;

impl MiniMaxCodeImporter {
    pub fn new() -> Self {
        Self
    }
}

impl Importer for MiniMaxCodeImporter {
    fn id(&self) -> &'static str {
        "minimaxcode"
    }

    fn display_name(&self) -> &'static str {
        "MiniMax Code"
    }

    fn source(&self) -> DataSource {
        DataSource::MiniMaxCode
    }

    fn version(&self) -> &'static str {
        "0.1.0"
    }

    fn import_guide(&self) -> ImportGuide {
        ImportGuide {
            importer_id: self.id().to_string(),
            source: self.source().as_str().to_string(),
            display_name: "MiniMax Code".to_string(),
            description: "MiniMax Code 桌面端与 CLI 本地会话".to_string(),
            support_status: "experimental".to_string(),
            support_summary: "本地 .minimax 数据目录".to_string(),
            recognition_hint: "Chatilus 读取 v2/sessions 下的 messages.jsonl，\
                               并用 v2/sqlite/runtime-state.sqlite 补全标题、工作目录和模型。\
                               压缩前的快照会与当前记录合并，隐藏会话和内部任务会话会跳过。\
                               可通过 MINIMAX_DATA_DIR 覆盖默认路径；桌面端若改过数据目录，\
                               也会读取本机 MiniMax 配置里的 localRuntimeDataParentDir。"
                .to_string(),
            methods: vec![
                ImportMethodGuide {
                    id: "data_dir".to_string(),
                    label: "选择 MiniMax Code 数据目录".to_string(),
                    kind: "directory".to_string(),
                    dialog_title: "选择 MiniMax Code 数据目录".to_string(),
                    extensions: Vec::new(),
                    hint: "选择含 v2/sessions 的 .minimax 目录。安装目录 ~/.minimax-code 里没有会话。"
                        .to_string(),
                    example_path: Some(platform_display_path(
                        r"%USERPROFILE%\.minimax",
                        "~/.minimax",
                        "~/.minimax",
                    )),
                    detected_default_path: None,
                    detected_default_label: None,
                },
                ImportMethodGuide {
                    id: "state_db".to_string(),
                    label: "选择 runtime-state.sqlite".to_string(),
                    kind: "file".to_string(),
                    dialog_title: "选择 MiniMax Code 数据库".to_string(),
                    extensions: vec!["sqlite".to_string(), "db".to_string()],
                    hint: "直接选择 v2/sqlite/runtime-state.sqlite。Chatilus 会回到对应的数据目录读取会话。"
                        .to_string(),
                    example_path: Some(platform_display_path(
                        r"%USERPROFILE%\.minimax\v2\sqlite\runtime-state.sqlite",
                        "~/.minimax/v2/sqlite/runtime-state.sqlite",
                        "~/.minimax/v2/sqlite/runtime-state.sqlite",
                    )),
                    detected_default_path: None,
                    detected_default_label: None,
                },
            ],
        }
    }

    fn detect(&self, input: &ImportInput) -> AppResult<ImportDetectResult> {
        let matched = resolve_minimax_home(&input.path).is_some();
        Ok(ImportDetectResult {
            matched,
            importer_id: self.id().to_string(),
            display_name: self.display_name().to_string(),
        })
    }

    fn preview(&self, input: &ImportInput) -> AppResult<ImportPreview> {
        let home = resolve_minimax_home(&input.path)
            .ok_or_else(|| format!("未找到 MiniMax Code 会话数据: {}", input.path.display()))?;
        let cache_root = home.join(".chatlens-extracted");
        let conversations = parse_minimax_home(&home, &cache_root)?;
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
        let home = resolve_minimax_home(&input.path)
            .ok_or_else(|| format!("未找到 MiniMax Code 会话数据: {}", input.path.display()))?;

        if let Some(callback) = &options.on_progress {
            callback(ImportProgress {
                phase: "parsing".to_string(),
                progress: 0.2,
                processed: 0,
                total: 1,
            });
        }

        let cache_root = home.join(".chatlens-extracted");
        let conversations = parse_minimax_home(&home, &cache_root)?;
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
            source_path: home.display().to_string(),
            files_processed: conversations.len(),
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
    use std::path::{Path, PathBuf};

    fn fixture_home(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "chatlens-minimax-{name}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("mkdir");
        dir
    }

    fn write_session(
        home: &Path,
        session_id: &str,
        encoded: &str,
        messages: &str,
        snapshot: Option<&str>,
    ) -> PathBuf {
        let session_dir = home
            .join("v2")
            .join("sessions")
            .join("2026")
            .join("12")
            .join("11")
            .join(format!("12-13-32-356-session_{encoded}"));
        fs::create_dir_all(&session_dir).expect("session dir");
        fs::write(
            session_dir.join("manifest.json"),
            format!(
                r#"{{"schemaVersion":1,"sessionId":"{session_id}","createdAtMs":1767225600000,"updatedAtMs":1767225615000,"source":"local-runtime","layout":"v2-final-dated-session"}}"#
            ),
        )
        .expect("manifest");
        fs::write(session_dir.join("messages.jsonl"), messages).expect("messages");
        if let Some(snapshot) = snapshot {
            let snaps = session_dir.join("snapshots");
            fs::create_dir_all(&snaps).expect("snapshots");
            fs::write(snaps.join("g000000000000--ctx.jsonl"), snapshot).expect("snapshot");
        }
        session_dir
    }

    fn write_catalog(home: &Path) {
        let sqlite_dir = home.join("v2").join("sqlite");
        fs::create_dir_all(&sqlite_dir).expect("sqlite dir");
        let conn = Connection::open(sqlite_dir.join("runtime-state.sqlite")).expect("open catalog");
        conn.execute_batch(
            "
            CREATE TABLE local_runtime_sessions (
              session_id TEXT PRIMARY KEY,
              title TEXT,
              workspace_dir TEXT,
              project_workspace_dir TEXT,
              is_default_workspace INTEGER NOT NULL DEFAULT 0,
              agent_name TEXT,
              visibility TEXT NOT NULL DEFAULT 'visible',
              session_kind TEXT NOT NULL DEFAULT 'conversation',
              created_at_ms INTEGER,
              updated_at_ms INTEGER,
              extra_data_json TEXT NOT NULL DEFAULT '{}',
              history_relative_dir TEXT
            );
            INSERT INTO local_runtime_sessions VALUES
              ('mvs_visible', 'Desktop chat', 'D:/work/demo', 'D:/work/demo', 0, 'mavis', 'visible', 'conversation', 1767225600000, 1767225615000, '{\"effectiveModel\":\"minimax/MiniMax-M4\"}', '2026/12/11/12-13-32-356-session_visible'),
              ('mvs_hidden', 'Hidden chat', 'D:/work/demo', 'D:/work/demo', 0, 'mavis', 'hidden', 'conversation', 1767225600000, 1767225615000, '{}', '2026/12/11/12-13-32-356-session_hidden'),
              ('mvs_task', 'Explore task', 'D:/work/demo', 'D:/work/demo', 0, 'explore', 'visible', 'task', 1767225600000, 1767225615000, '{}', '2026/12/11/12-13-32-356-session_task');
            ",
        )
        .expect("catalog");
    }

    #[test]
    fn import_reads_visible_session_and_skips_internal_ones() {
        let home = fixture_home("import");
        write_catalog(&home);
        let png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
        write_session(
            &home,
            "mvs_visible",
            "visible",
            &format!(
                "{}\n{}\n{}\n{}\n{}\n",
                r#"{"message_id":"msg_user","turn_id":"t1","message":{"role":"user","content":[{"type":"text","text":"hello minimax"}],"canonicalTextRange":{"startOffset":0,"endOffset":13},"timestamp":1767225600000}}"#,
                r#"{"message_id":"msg_custom","turn_id":"t1","message":{"role":"custom","customType":"todo_reminder","display":false,"content":"hidden reminder","timestamp":1767225600005}}"#,
                format!(
                    r#"{{"message_id":"msg_ai","turn_id":"t1","message":{{"role":"assistant","provider":"minimax","model":"MiniMax-M4","timestamp":1767225601000,"content":[{{"type":"thinking","thinking":"plan first"}},{{"type":"toolCall","id":"call_01","name":"Read","arguments":{{"file_path":"src/main.rs"}}}},{{"type":"image","mimeType":"image/png","data":"{png}"}}]}}}}"#
                ),
                r#"{"message_id":"msg_tool","turn_id":"t1","message":{"role":"toolResult","toolCallId":"call_01","toolName":"Read","isError":false,"timestamp":1767225601050,"content":[{"type":"text","text":"fn main() {}"}]}}"#,
                r#"{"message_id":"msg_done","turn_id":"t1","message":{"role":"assistant","provider":"minimax","model":"MiniMax-M4","timestamp":1767225602000,"content":[{"type":"text","text":"No unused imports."}]}}"#,
            ),
            Some(
                r#"{"message_id":"msg_old","turn_id":"t0","message":{"role":"user","content":"earlier prompt","timestamp":1767225590000}}
"#,
            ),
        );
        write_session(
            &home,
            "mvs_hidden",
            "hidden",
            r#"{"message_id":"h1","turn_id":"t1","message":{"role":"user","content":"secret","timestamp":1767225600000}}"#,
            None,
        );
        write_session(
            &home,
            "mvs_task",
            "task",
            r#"{"message_id":"t1","turn_id":"t1","message":{"role":"user","content":"explore","timestamp":1767225600000}}"#,
            None,
        );

        let importer = MiniMaxCodeImporter::new();
        let detected = importer
            .detect(&ImportInput { path: home.clone() })
            .expect("detect");
        assert!(detected.matched);
        assert_eq!(detected.importer_id, "minimaxcode");

        let preview = importer
            .preview(&ImportInput {
                path: home.join("v2").join("sqlite").join("runtime-state.sqlite"),
            })
            .expect("preview");
        assert_eq!(preview.conversation_count, 1);

        let result = importer
            .import(
                &ImportInput { path: home.clone() },
                &ImportOptions::default(),
            )
            .expect("import");
        assert_eq!(result.source, DataSource::MiniMaxCode);
        assert_eq!(result.package.conversations.len(), 1);
        let conversation = &result.package.conversations[0];
        assert_eq!(conversation.id, "mvs_visible");
        assert_eq!(conversation.title, "Desktop chat");
        assert_eq!(conversation.model.as_deref(), Some("minimax/MiniMax-M4"));
        assert!(conversation
            .messages
            .iter()
            .any(|message| message.content.contains("earlier prompt")));
        assert!(conversation
            .messages
            .iter()
            .any(|message| message.role == "user" && message.content == "hello minimax"));
        assert!(conversation
            .messages
            .iter()
            .all(|message| !message.content.contains("hidden reminder")));
        assert_eq!(
            conversation
                .messages
                .iter()
                .filter(|message| message.role == "user" && message.content == "hello minimax")
                .count(),
            1
        );
        assert!(conversation
            .messages
            .iter()
            .any(|message| message.content.contains("_Thinking:_")
                && message.content.contains("plan first")));
        assert!(conversation
            .messages
            .iter()
            .any(|message| message.role == "tool" && message.content.contains("fn main()")));
        assert!(conversation
            .messages
            .iter()
            .flat_map(|message| &message.attachments)
            .any(|attachment| attachment.path.as_ref().is_some_and(|path| Path::new(path).is_file())));
        assert!(conversation
            .source_contexts
            .iter()
            .any(|context| context.context_type == "folder" && context.name == "demo"));
        assert!(conversation
            .source_contexts
            .iter()
            .any(|context| context.context_type == "agent" && context.name == "mavis"));

        let _ = fs::remove_dir_all(home);
    }

    #[test]
    fn default_data_dir_detects_local_store_when_present() {
        let dir = default_minimax_data_dir();
        if resolve_minimax_home(&dir).is_none() {
            return;
        }
        let importer = MiniMaxCodeImporter::new();
        let result = importer
            .detect(&ImportInput { path: dir })
            .expect("detect");
        assert!(result.matched);
    }

    #[test]
    fn import_reads_local_minimax_store_when_present() {
        let dir = default_minimax_data_dir();
        let Some(home) = resolve_minimax_home(&dir) else {
            return;
        };
        let importer = MiniMaxCodeImporter::new();
        let result = importer
            .import(&ImportInput { path: home.clone() }, &ImportOptions::default())
            .expect("import");
        assert_eq!(result.source, DataSource::MiniMaxCode);
        assert!(!result.package.conversations.is_empty());
        assert!(result
            .package
            .conversations
            .iter()
            .any(|conversation| conversation.messages.iter().any(|message| {
                message.role == "user" && !message.content.trim().is_empty()
            })));
        assert!(result
            .package
            .conversations
            .iter()
            .any(|conversation| conversation.messages.iter().any(|message| {
                message.role == "assistant" && !message.content.trim().is_empty()
            })));
        let _ = fs::remove_dir_all(home.join(".chatlens-extracted"));
    }
}
