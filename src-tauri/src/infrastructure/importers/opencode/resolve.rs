use std::path::{Path, PathBuf};

pub fn default_opencode_data_dir() -> PathBuf {
    if let Ok(db) = std::env::var("OPENCODE_DB") {
        let path = PathBuf::from(db);
        if path.is_file() {
            if let Some(parent) = path.parent() {
                return parent.to_path_buf();
            }
        }
        if path.is_dir() {
            return path;
        }
    }

    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        return PathBuf::from(xdg).join("opencode");
    }

    std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .map(|home| PathBuf::from(home).join(".local").join("share").join("opencode"))
        .unwrap_or_else(|_| PathBuf::from(".local/share/opencode"))
}

pub fn resolve_opencode_data_dir(input: &Path) -> Option<PathBuf> {
    if let Some(dir) = opencode_dir_from_db(input) {
        return Some(dir);
    }

    let candidates = [
        input.to_path_buf(),
        input.join("opencode"),
        input.join(".local").join("share").join("opencode"),
    ];

    for candidate in candidates {
        if candidate.is_dir() && resolve_opencode_db(&candidate).is_some() {
            return Some(candidate);
        }
    }

    None
}

pub fn resolve_opencode_db(input: &Path) -> Option<PathBuf> {
    if input.is_file() && is_opencode_db(input) {
        return Some(input.to_path_buf());
    }

    let dir = if input.is_dir() {
        input.to_path_buf()
    } else {
        resolve_opencode_data_dir(input)?
    };

    for name in ["opencode.db"] {
        let candidate = dir.join(name);
        if is_opencode_db(&candidate) {
            return Some(candidate);
        }
    }

    // Non-stable channels may use opencode-<channel>.db
    let entries = std::fs::read_dir(&dir).ok()?;
    let mut matches = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = path.file_name()?.to_str()?;
        if name.starts_with("opencode") && name.ends_with(".db") && is_opencode_db(&path) {
            matches.push(path);
        }
    }
    matches.sort();
    matches.pop()
}

fn opencode_dir_from_db(path: &Path) -> Option<PathBuf> {
    if path.is_file() && is_opencode_db(path) {
        return path.parent().map(Path::to_path_buf);
    }
    None
}

pub fn is_opencode_db(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }

    let uri = format!(
        "file:{}?mode=ro",
        path.to_string_lossy().replace('\\', "/")
    );
    let Ok(conn) = rusqlite::Connection::open_with_flags(
        uri,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_URI,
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

    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_local_opencode_db_if_present() {
        let dir = default_opencode_data_dir();
        if !dir.is_dir() {
            return;
        }
        assert!(resolve_opencode_data_dir(&dir).is_some());
        assert!(resolve_opencode_db(&dir).is_some());
    }
}
