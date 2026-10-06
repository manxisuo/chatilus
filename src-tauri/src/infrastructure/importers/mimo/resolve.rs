use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags};

/// Xiaomi MiMo Desktop writes sessions into the MiMo Code database.
/// Desktop sessions are the rows whose `version` starts with `desktop-`.
pub fn default_mimo_data_dir() -> PathBuf {
    if let Ok(home) = std::env::var("MIMOCODE_HOME") {
        let path = PathBuf::from(home);
        if path.is_dir() {
            return path;
        }
    }

    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        return PathBuf::from(xdg).join("mimocode");
    }

    std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .map(|home| {
            PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("mimocode")
        })
        .unwrap_or_else(|_| PathBuf::from(".local/share/mimocode"))
}

pub fn resolve_mimo_db(input: &Path) -> Option<PathBuf> {
    if input.is_file() && is_mimo_desktop_db(input) {
        return Some(input.to_path_buf());
    }
    if !input.is_dir() {
        return None;
    }

    for candidate in [
        input.join("mimocode.db"),
        input.join("data").join("mimocode.db"),
    ] {
        if is_mimo_desktop_db(&candidate) {
            return Some(candidate);
        }
    }

    None
}

pub fn is_mimo_desktop_db(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }

    let uri = format!("file:{}?mode=ro", path.to_string_lossy().replace('\\', "/"));
    let Ok(conn) = Connection::open_with_flags(
        uri,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
    ) else {
        return false;
    };

    for table in ["session", "message", "part"] {
        let Ok(found) = conn.query_row(
            "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1 LIMIT 1",
            [table],
            |row| row.get::<_, i32>(0),
        ) else {
            return false;
        };
        if found != 1 {
            return false;
        }
    }

    conn.query_row(
        "SELECT 1 FROM session WHERE version LIKE 'desktop-%' LIMIT 1",
        [],
        |row| row.get::<_, i32>(0),
    )
    .ok()
    .is_some_and(|found| found == 1)
}
