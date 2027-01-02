use crate::error::{AppError, AppResult};
use std::fs::{self, File};
use std::io::{copy, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::domain::models::ImportProgress;
use crate::domain::ports::Importer;
use crate::infrastructure::importers::{default_importer_registry, ImporterRegistry};

pub struct ResolvedImportPath {
    pub export_dir: PathBuf,
    pub cleanup: Option<TempExtractDir>,
    pub export_label: String,
    pub importer_id: String,
    pub importer_display_name: String,
    pub user_selected: bool,
}

pub struct TempExtractDir {
    path: PathBuf,
}

impl TempExtractDir {
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempExtractDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

pub fn resolve_import_path_for_importer(
    input_path: &Path,
    importer_id: &str,
    registry: &ImporterRegistry,
    on_progress: Option<Arc<dyn Fn(ImportProgress) + Send + Sync>>,
) -> AppResult<ResolvedImportPath> {
    let importer = registry
        .by_id(importer_id)
        .ok_or_else(|| format!("未知数据源: {importer_id}"))?;

    if input_path.is_dir() {
        return resolve_directory_for_importer(input_path, importer_id, registry, on_progress);
    }

    if input_path.is_file() {
        if is_zip_file(input_path) {
            if !importer_supports_zip(importer) {
                return Err(format!(
                    "{} 不支持 ZIP 文件，请选择目录或其它文件类型",
                    importer.display_name()
                ).into());
            }
            report(on_progress.as_ref(), "extracting", 0, 1, 0.02);
            let cleanup = TempExtractDir {
                path: create_extract_dir(input_path)?,
            };
            extract_zip(input_path, cleanup.path())?;
            report(on_progress.as_ref(), "extracting", 1, 1, 0.18);
            extract_nested_zips(cleanup.path(), on_progress.clone())?;
            let (export_dir, detect) =
                registry.find_export_root_for_importer(cleanup.path(), importer_id)?;
            let export_label = export_label_from_path(input_path);
            return Ok(ResolvedImportPath {
                export_dir,
                cleanup: Some(cleanup),
                export_label,
                importer_id: detect.importer_id,
                importer_display_name: detect.display_name,
                user_selected: true,
            });
        }

        let detect = registry.detect_with_importer(input_path, importer_id, true)?;
        let export_label = export_label_from_path(input_path);
        return Ok(ResolvedImportPath {
            export_dir: input_path.to_path_buf(),
            cleanup: None,
            export_label,
            importer_id: detect.importer_id,
            importer_display_name: detect.display_name,
            user_selected: true,
        });
    }

    Err(format!(
        "路径不存在或不是 {} 支持的导入格式: {}",
        importer.display_name(),
        input_path.display()
    ).into())
}

pub fn resolve_import_path(
    input_path: &Path,
    on_progress: Option<Arc<dyn Fn(ImportProgress) + Send + Sync>>,
) -> AppResult<ResolvedImportPath> {
    resolve_import_path_with_registry(input_path, &default_importer_registry(), on_progress)
}

pub fn resolve_import_path_with_registry(
    input_path: &Path,
    registry: &ImporterRegistry,
    on_progress: Option<Arc<dyn Fn(ImportProgress) + Send + Sync>>,
) -> AppResult<ResolvedImportPath> {
    if input_path.is_dir() {
        return resolve_directory(input_path, registry, on_progress);
    }

    if input_path.is_file() {
        if is_zip_file(input_path) {
            report(on_progress.as_ref(), "extracting", 0, 1, 0.02);
            let cleanup = TempExtractDir {
                path: create_extract_dir(input_path)?,
            };
            extract_zip(input_path, cleanup.path())?;
            report(on_progress.as_ref(), "extracting", 1, 1, 0.18);
            extract_nested_zips(cleanup.path(), on_progress.clone())?;
            let (export_dir, detect) = registry.find_export_root(cleanup.path())?;
            let export_label = export_label_from_path(input_path);
            return Ok(ResolvedImportPath {
                export_dir,
                cleanup: Some(cleanup),
                export_label,
                importer_id: detect.importer_id,
                importer_display_name: detect.display_name,
                user_selected: false,
            });
        }

        if let Ok(detect) = registry.detect(input_path) {
            let export_label = export_label_from_path(input_path);
            return Ok(ResolvedImportPath {
                export_dir: input_path.to_path_buf(),
                cleanup: None,
                export_label,
                importer_id: detect.importer_id,
                importer_display_name: detect.display_name,
                user_selected: false,
            });
        }
    }

    Err(format!(
        "路径不存在或不是支持的导入格式（目录 / zip / Cursor state.vscdb / Codex state.sqlite）: {}",
        input_path.display()
    ).into())
}

fn resolve_directory_for_importer(
    input_path: &Path,
    importer_id: &str,
    registry: &ImporterRegistry,
    on_progress: Option<Arc<dyn Fn(ImportProgress) + Send + Sync>>,
) -> AppResult<ResolvedImportPath> {
    match registry.find_export_root_for_importer(input_path, importer_id) {
        Ok((export_dir, detect)) => Ok(ResolvedImportPath {
            export_dir,
            cleanup: None,
            export_label: export_label_from_path(input_path),
            importer_id: detect.importer_id,
            importer_display_name: detect.display_name,
            user_selected: true,
        }),
        Err(original) => {
            let Some(cleanup) = extract_directory_zips(input_path, on_progress.clone())? else {
                return Err(original);
            };
            let (export_dir, detect) =
                registry.find_export_root_for_importer(cleanup.path(), importer_id)?;
            Ok(ResolvedImportPath {
                export_dir,
                cleanup: Some(cleanup),
                export_label: export_label_from_path(input_path),
                importer_id: detect.importer_id,
                importer_display_name: detect.display_name,
                user_selected: true,
            })
        }
    }
}

fn resolve_directory(
    input_path: &Path,
    registry: &ImporterRegistry,
    on_progress: Option<Arc<dyn Fn(ImportProgress) + Send + Sync>>,
) -> AppResult<ResolvedImportPath> {
    match registry.find_export_root(input_path) {
        Ok((export_dir, detect)) => Ok(ResolvedImportPath {
            export_dir,
            cleanup: None,
            export_label: export_label_from_path(input_path),
            importer_id: detect.importer_id,
            importer_display_name: detect.display_name,
            user_selected: false,
        }),
        Err(original) => {
            let Some(cleanup) = extract_directory_zips(input_path, on_progress.clone())? else {
                return Err(original);
            };
            let (export_dir, detect) = registry.find_export_root(cleanup.path())?;
            Ok(ResolvedImportPath {
                export_dir,
                cleanup: Some(cleanup),
                export_label: export_label_from_path(input_path),
                importer_id: detect.importer_id,
                importer_display_name: detect.display_name,
                user_selected: false,
            })
        }
    }
}

fn extract_directory_zips(
    input_path: &Path,
    on_progress: Option<Arc<dyn Fn(ImportProgress) + Send + Sync>>,
) -> AppResult<Option<TempExtractDir>> {
    let zip_files = collect_zip_files(input_path)?;
    if zip_files.is_empty() {
        return Ok(None);
    }

    report(on_progress.as_ref(), "extracting", 0, zip_files.len(), 0.02);
    let cleanup = TempExtractDir {
        path: create_extract_dir(input_path)?,
    };
    copy_non_zip_files(input_path, cleanup.path())?;
    for zip_path in &zip_files {
        let dest_dir = cleanup.path().join(
            zip_path
                .file_stem()
                .and_then(|name| name.to_str())
                .unwrap_or("nested"),
        );
        extract_zip(zip_path, &dest_dir)?;
    }
    extract_nested_zips(cleanup.path(), on_progress)?;
    Ok(Some(cleanup))
}

fn copy_non_zip_files(source: &Path, dest: &Path) -> AppResult<()> {
    fs::create_dir_all(dest)
        .map_err(|e| format!("创建临时目录失败 ({}): {e}", dest.display()))?;

    for entry in fs::read_dir(source)
        .map_err(|e| format!("无法读取目录 {}: {e}", source.display()))?
    {
        let entry = entry.map_err(|e| AppError::Msg(format!("读取目录项失败: {e}")))?;
        let from = entry.path();
        let to = dest.join(entry.file_name());
        if from.is_dir() {
            copy_non_zip_files(&from, &to)?;
        } else if !is_zip_file(&from) {
            fs::copy(&from, &to).map_err(|e| {
                format!(
                    "复制导出文件失败 ({} -> {}): {e}",
                    from.display(),
                    to.display()
                )
            })?;
        }
    }

    Ok(())
}

fn importer_supports_zip(importer: &dyn Importer) -> bool {
    importer.import_guide().methods.iter().any(|method| {
        method.kind == "file"
            && method
                .extensions
                .iter()
                .any(|ext| ext.eq_ignore_ascii_case("zip"))
    })
}

fn export_label_from_path(path: &Path) -> String {
    path.file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or("export")
        .to_string()
}

fn is_zip_file(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }

    if path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
    {
        return true;
    }

    let mut header = [0_u8; 4];
    let Ok(mut file) = File::open(path) else {
        return false;
    };
    file.read_exact(&mut header).is_ok() && header[0] == 0x50 && header[1] == 0x4B
}

fn create_extract_dir(zip_path: &Path) -> AppResult<PathBuf> {
    let base = std::env::temp_dir().join("chatlens-import");
    fs::create_dir_all(&base).map_err(|e| AppError::Msg(format!("无法创建临时目录: {e}")))?;
    let dir = base.join(format!(
        "{}-{}",
        zip_path
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or("export"),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_millis())
            .unwrap_or(0)
    ));
    fs::create_dir_all(&dir).map_err(|e| AppError::Msg(format!("无法创建解压目录: {e}")))?;
    Ok(dir)
}

fn extract_zip(zip_path: &Path, dest_dir: &Path) -> AppResult<()> {
    fs::create_dir_all(dest_dir).map_err(|e| AppError::Msg(format!("无法创建解压目录: {e}")))?;
    let file =
        File::open(zip_path).map_err(|e| format!("无法打开 zip 文件 {}: {e}", zip_path.display()))?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| AppError::Msg(format!("无法读取 zip 文件: {e}")))?;

    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|e| AppError::Msg(format!("读取 zip 条目失败: {e}")))?;
        let entry_path = match entry.enclosed_name() {
            Some(path) => dest_dir.join(path),
            None => continue,
        };

        if entry.name().ends_with('/') {
            fs::create_dir_all(&entry_path)
                .map_err(|e| format!("创建目录 {} 失败: {e}", entry_path.display()))?;
            continue;
        }

        if let Some(parent) = entry_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("创建目录 {} 失败: {e}", parent.display()))?;
        }

        let mut outfile = File::create(&entry_path)
            .map_err(|e| format!("创建文件 {} 失败: {e}", entry_path.display()))?;
        copy(&mut entry, &mut outfile).map_err(|e| AppError::Msg(format!("解压文件失败: {e}")))?;
    }

    Ok(())
}

fn extract_nested_zips(
    root: &Path,
    on_progress: Option<Arc<dyn Fn(ImportProgress) + Send + Sync>>,
) -> AppResult<()> {
    let mut pending = collect_zip_files(root)?;
    let mut processed = 0usize;
    let initial_total = pending.len().max(1);

    while let Some(zip_path) = pending.pop() {
        let dest_dir = zip_path
            .parent()
            .ok_or_else(|| format!("无法确定 {} 的父目录", zip_path.display()))?
            .join(
                zip_path
                    .file_stem()
                    .and_then(|name| name.to_str())
                    .unwrap_or("nested"),
            );
        extract_zip(&zip_path, &dest_dir)?;
        pending.extend(collect_zip_files(&dest_dir)?);
        processed += 1;
        let progress = 0.18 + (processed as f64 / initial_total as f64) * 0.02;
        report(
            on_progress.as_ref(),
            "extracting",
            processed,
            initial_total,
            progress.min(0.2),
        );
    }

    Ok(())
}

fn collect_zip_files(root: &Path) -> AppResult<Vec<PathBuf>> {
    let mut files = Vec::new();
    collect_zip_files_recursively(root, &mut files)?;
    files.sort();
    Ok(files)
}

fn collect_zip_files_recursively(dir: &Path, files: &mut Vec<PathBuf>) -> AppResult<()> {
    for entry in fs::read_dir(dir).map_err(|e| format!("无法读取目录 {}: {e}", dir.display()))? {
        let entry = entry.map_err(|e| AppError::Msg(format!("读取目录项失败: {e}")))?;
        let path = entry.path();
        if path.is_dir() {
            collect_zip_files_recursively(&path, files)?;
        } else if is_zip_file(&path) {
            files.push(path);
        }
    }
    Ok(())
}

fn report(
    on_progress: Option<&Arc<dyn Fn(ImportProgress) + Send + Sync>>,
    phase: &str,
    processed: usize,
    total: usize,
    progress: f64,
) {
    if let Some(callback) = on_progress {
        callback(ImportProgress {
            phase: phase.to_string(),
            progress,
            processed,
            total: total.max(1),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::importers::chatgpt::find_conversation_files;
    use std::path::PathBuf;

    fn write_test_zip(path: &Path, json_name: &str, json_body: &str) {
        use std::io::Write;
        use zip::write::SimpleFileOptions;
        use zip::ZipWriter;

        let file = File::create(path).expect("create zip");
        let mut zip = ZipWriter::new(file);
        zip.start_file(
            json_name,
            SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored),
        )
        .expect("start file");
        zip.write_all(json_body.as_bytes()).expect("write json");
        zip.finish().expect("finish zip");
    }

    #[test]
    fn unified_chatgpt_entry_resolves_nested_manifest_zip() {
        use std::io::Write;
        let base = std::env::temp_dir().join(format!("chatilus-format-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&base).unwrap();
        let path = base.join("export.zip");
        let mut zip = zip::ZipWriter::new(File::create(&path).unwrap());
        for (name, body) in [
            ("export_manifest.json", r#"{"version":1}"#),
            ("conversations-000.json", "[]"),
            ("conversation_asset_file_names.json", "{}"),
        ] {
            zip.start_file(format!("export/{name}"), zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        let registry = crate::infrastructure::importers::default_importer_registry();
        let resolved = resolve_import_path_for_importer(&path, "chatgpt", &registry, None).unwrap();
        assert_eq!(resolved.importer_id, "chatgpt-v1");
        assert!(resolved.export_dir.ends_with("export"));
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn resolves_local_claude_download_directory() {
        let dir = PathBuf::from(r"D:\Dev\LLM导出数据\Claude");
        if !dir.is_dir() {
            return;
        }

        let registry = crate::infrastructure::importers::default_importer_registry();
        let resolved = resolve_import_path_for_importer(&dir, "claude", &registry, None)
            .expect("resolve claude download directory");
        assert_eq!(resolved.importer_id, "claude");
        assert!(resolved.export_dir.join("conversations.json").is_file());

        let importer = crate::infrastructure::importers::claude::ClaudeImporter::new();
        let result = importer
            .import(
                &crate::domain::ports::ImportInput {
                    path: resolved.export_dir.clone(),
                },
                &crate::domain::ports::ImportOptions::default(),
            )
            .expect("import claude");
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

    #[test]
    fn extracts_claude_zip_directory() {
        use std::io::Write;
        let base = std::env::temp_dir().join(format!("chatilus-claude-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&base).unwrap();
        let zip_path = base.join("conversations-000.zip");
        let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/claude-export/conversations.json");
        let body = fs::read_to_string(fixture).unwrap();
        let mut zip = zip::ZipWriter::new(File::create(&zip_path).unwrap());
        zip.start_file(
            "conversations.json",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        zip.write_all(body.as_bytes()).unwrap();
        zip.finish().unwrap();

        let registry = crate::infrastructure::importers::default_importer_registry();
        let resolved = resolve_import_path_for_importer(&base, "claude", &registry, None).unwrap();
        assert_eq!(resolved.importer_id, "claude");
        assert!(resolved.export_dir.join("conversations.json").is_file());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn extracts_zip_and_finds_export_root() {
        let base = std::env::temp_dir().join(format!(
            "chatlens-zip-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis()
        ));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).expect("mkdir");

        let zip_path = base.join("sample-export.zip");
        write_test_zip(
            &zip_path,
            "conversations-000.json",
            r#"[{"id":"c1","title":"Test","mapping":{},"current_node":null}]"#,
        );

        let resolved = resolve_import_path(&zip_path, None).expect("resolve");
        assert!(find_conversation_files(&resolved.export_dir).is_ok());
        assert_eq!(resolved.export_label, "sample-export");
        assert_eq!(resolved.importer_id, "chatgpt");
    }

    #[test]
    fn resolves_grok_zip_export_if_present() {
        use crate::infrastructure::importers::grok::resolve_grok_export_root;

        let zip_path = std::path::PathBuf::from(
            r"D:\Personal\Grok\720f08bb-5c35-4197-af4a-d5e9b2b31efb.zip",
        );
        if !zip_path.is_file() {
            return;
        }

        let registry = default_importer_registry();
        let resolved = resolve_import_path_for_importer(&zip_path, "grok", &registry, None)
            .expect("resolve grok zip");
        assert_eq!(resolved.importer_id, "grok");
        let export_root = resolve_grok_export_root(&resolved.export_dir).expect("grok root");
        assert!(export_root.join("prod-grok-backend.json").is_file());
    }

    #[test]
    fn resolves_cursor_vscdb_file() {
        use crate::infrastructure::importers::cursor::resolve_cursor_db_path;

        let db = std::env::var("APPDATA")
            .map(|appdata| {
                std::path::PathBuf::from(appdata)
                    .join("Cursor")
                    .join("User")
                    .join("globalStorage")
                    .join("state.vscdb")
            })
            .unwrap_or_default();
        if !db.is_file() {
            return;
        }

        let resolved = resolve_import_path(&db, None).expect("resolve");
        assert_eq!(resolved.importer_id, "cursor");
        assert_eq!(resolved.export_dir, db);
        assert_eq!(resolve_cursor_db_path(&resolved.export_dir).as_deref(), Some(db.as_path()));
    }
}
