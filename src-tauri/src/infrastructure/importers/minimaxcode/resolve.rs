use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags};
use serde_json::Value;

const STATE_DB_NAME: &str = "runtime-state.sqlite";
const DESKTOP_CONFIG_NAME: &str = "minimax-agent-cn-config.json";

pub fn default_minimax_data_dir() -> PathBuf {
    if let Some(path) = env_data_dir("MINIMAX_DATA_DIR") {
        return path;
    }
    if let Some(path) = env_data_dir("MAVIS_DATA_DIR") {
        return path;
    }
    if let Some(path) = desktop_current_data_dir() {
        return path;
    }

    user_home()
        .map(|home| home.join(".minimax"))
        .unwrap_or_else(|| PathBuf::from(".minimax"))
}

pub fn resolve_minimax_home(input: &Path) -> Option<PathBuf> {
    if input.is_file() {
        return home_from_state_db(input).or_else(|| {
            input
                .file_name()
                .and_then(|name| name.to_str())
                .filter(|name| *name == "messages.jsonl" || *name == "manifest.json")
                .and_then(|_| input.parent())
                .and_then(home_from_session_dir)
        });
    }
    if !input.is_dir() {
        return None;
    }

    for candidate in home_candidates(input) {
        if looks_like_minimax_home(&candidate) {
            return Some(candidate);
        }
    }
    None
}

pub fn sessions_root(home: &Path) -> PathBuf {
    home.join("v2").join("sessions")
}

pub fn state_db_path(home: &Path) -> PathBuf {
    home.join("v2").join("sqlite").join(STATE_DB_NAME)
}

pub fn list_session_dirs(home: &Path) -> Vec<PathBuf> {
    let root = sessions_root(home);
    if !root.is_dir() {
        return Vec::new();
    }

    let mut dirs = Vec::new();
    collect_session_dirs(&root, &mut dirs, 0);
    dirs.sort();
    dirs
}

pub fn is_minimax_session_dir(path: &Path) -> bool {
    if !path.is_dir() {
        return false;
    }
    if path
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with(".history-mutation-"))
    {
        return false;
    }
    let messages = path.join("messages.jsonl");
    if !messages.is_file() {
        return false;
    }
    match read_manifest(path) {
        Some(manifest) => manifest_looks_like_minimax(&manifest),
        None => path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.contains("session_")),
    }
}

fn home_candidates(input: &Path) -> Vec<PathBuf> {
    let mut candidates = vec![
        input.to_path_buf(),
        input.join(".minimax"),
        input.join("v2"),
    ];
    if input.file_name().and_then(|name| name.to_str()) == Some("v2") {
        if let Some(parent) = input.parent() {
            candidates.push(parent.to_path_buf());
        }
    }
    if input.file_name().and_then(|name| name.to_str()) == Some("sessions") {
        if let Some(v2) = input.parent() {
            if v2.file_name().and_then(|name| name.to_str()) == Some("v2") {
                if let Some(home) = v2.parent() {
                    candidates.push(home.to_path_buf());
                }
            }
        }
    }
    if input.file_name().and_then(|name| name.to_str()) == Some("sqlite") {
        if let Some(v2) = input.parent() {
            if let Some(home) = v2.parent() {
                candidates.push(home.to_path_buf());
            }
        }
    }
    if is_minimax_session_dir(input) {
        if let Some(home) = home_from_session_dir(input) {
            candidates.push(home);
        }
    }
    candidates
}

fn looks_like_minimax_home(home: &Path) -> bool {
    if !home.is_dir() {
        return false;
    }
    let db = state_db_path(home);
    if db.is_file() && is_minimax_state_db(&db) {
        return true;
    }
    !list_session_dirs(home).is_empty()
}

fn home_from_state_db(path: &Path) -> Option<PathBuf> {
    if !is_minimax_state_db(path) {
        return None;
    }
    let sqlite_dir = path.parent()?;
    let v2 = sqlite_dir.parent()?;
    let home = v2.parent()?;
    looks_like_minimax_home(home).then(|| home.to_path_buf())
}

fn home_from_session_dir(session_dir: &Path) -> Option<PathBuf> {
    // .../v2/sessions/YYYY/MM/DD/<session>
    let day = session_dir.parent()?;
    let month = day.parent()?;
    let year = month.parent()?;
    let sessions = year.parent()?;
    let v2 = sessions.parent()?;
    let home = v2.parent()?;
    (sessions.file_name().and_then(|name| name.to_str()) == Some("sessions")
        && v2.file_name().and_then(|name| name.to_str()) == Some("v2")
        && looks_like_minimax_home(home))
    .then(|| home.to_path_buf())
}

fn collect_session_dirs(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    if depth > 6 {
        return;
    }
    if is_minimax_session_dir(dir) {
        out.push(dir.to_path_buf());
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name == "snapshots" || name == "reports" || name.starts_with(".history-mutation-") {
            continue;
        }
        collect_session_dirs(&path, out, depth + 1);
    }
}

fn read_manifest(session_dir: &Path) -> Option<Value> {
    let raw = fs::read_to_string(session_dir.join("manifest.json")).ok()?;
    serde_json::from_str(&raw).ok()
}

fn manifest_looks_like_minimax(manifest: &Value) -> bool {
    let layout = manifest.get("layout").and_then(Value::as_str).unwrap_or("");
    let source = manifest.get("source").and_then(Value::as_str).unwrap_or("");
    let session_id = manifest
        .get("sessionId")
        .and_then(Value::as_str)
        .unwrap_or("");
    (layout == "v2-final-dated-session" || source == "local-runtime") && !session_id.trim().is_empty()
}

pub fn is_minimax_state_db(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    let Some(conn) = open_sqlite_readonly(path) else {
        return false;
    };
    conn.query_row(
        "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'local_runtime_sessions' LIMIT 1",
        [],
        |row| row.get::<_, i32>(0),
    )
    .ok()
    .is_some_and(|found| found == 1)
}

pub fn open_sqlite_readonly(path: &Path) -> Option<Connection> {
    let uri = format!(
        "file:{}?mode=ro",
        path.to_string_lossy().replace('\\', "/")
    );
    let conn = Connection::open_with_flags(
        uri,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
    )
    .ok()?;
    let _ = conn.busy_timeout(std::time::Duration::from_millis(2000));
    Some(conn)
}

fn env_data_dir(key: &str) -> Option<PathBuf> {
    let value = std::env::var(key).ok()?;
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(PathBuf::from(trimmed))
}

fn desktop_current_data_dir() -> Option<PathBuf> {
    let config = desktop_config_path()?;
    let raw = fs::read_to_string(config).ok()?;
    let value: Value = serde_json::from_str(&raw).ok()?;
    let parent = value
        .pointer("/config/localRuntimeDataParentDir")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())?;
    let home = PathBuf::from(parent).join(".minimax");
    looks_like_minimax_home(&home).then_some(home)
}

fn desktop_config_path() -> Option<PathBuf> {
    let appdata = std::env::var("APPDATA").ok().filter(|value| !value.is_empty())?;
    let candidates = [
        PathBuf::from(&appdata)
            .join("MiniMax")
            .join(DESKTOP_CONFIG_NAME),
        PathBuf::from(&appdata)
            .join("MiniMax Code")
            .join(DESKTOP_CONFIG_NAME),
    ];
    candidates.into_iter().find(|path| path.is_file())
}

fn user_home() -> Option<PathBuf> {
    std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .ok()
        .filter(|value| !value.trim().is_empty())
        .map(PathBuf::from)
}
