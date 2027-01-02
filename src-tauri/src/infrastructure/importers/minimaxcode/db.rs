use std::collections::HashMap;
use std::path::Path;

use serde_json::Value;

use super::resolve::{open_sqlite_readonly, state_db_path};

#[derive(Debug, Clone, Default)]
pub struct MiniMaxSessionMeta {
    pub title: Option<String>,
    pub workspace_dir: Option<String>,
    pub project_workspace_dir: Option<String>,
    pub is_default_workspace: bool,
    pub agent_name: Option<String>,
    pub visibility: Option<String>,
    pub session_kind: Option<String>,
    pub created_at_ms: Option<i64>,
    pub updated_at_ms: Option<i64>,
    pub model: Option<String>,
    pub history_relative_dir: Option<String>,
}

pub fn load_session_index(home: &Path) -> HashMap<String, MiniMaxSessionMeta> {
    let db = state_db_path(home);
    let Some(conn) = open_sqlite_readonly(&db) else {
        return HashMap::new();
    };

    let mut stmt = match conn.prepare(
        "SELECT session_id, title, workspace_dir, project_workspace_dir, is_default_workspace,
                agent_name, visibility, session_kind, created_at_ms, updated_at_ms,
                extra_data_json, history_relative_dir
         FROM local_runtime_sessions",
    ) {
        Ok(stmt) => stmt,
        Err(_) => return HashMap::new(),
    };

    let rows = stmt.query_map([], |row| {
        let extra: String = row.get::<_, Option<String>>(10)?.unwrap_or_else(|| "{}".to_string());
        Ok((
            row.get::<_, String>(0)?,
            MiniMaxSessionMeta {
                title: nonempty(row.get::<_, Option<String>>(1)?),
                workspace_dir: nonempty(row.get::<_, Option<String>>(2)?),
                project_workspace_dir: nonempty(row.get::<_, Option<String>>(3)?),
                is_default_workspace: row.get::<_, Option<i64>>(4)?.unwrap_or(0) == 1,
                agent_name: nonempty(row.get::<_, Option<String>>(5)?),
                visibility: nonempty(row.get::<_, Option<String>>(6)?),
                session_kind: nonempty(row.get::<_, Option<String>>(7)?),
                created_at_ms: row.get(8)?,
                updated_at_ms: row.get(9)?,
                model: model_from_extra(&extra),
                history_relative_dir: nonempty(row.get::<_, Option<String>>(11)?),
            },
        ))
    });

    let Ok(rows) = rows else {
        return HashMap::new();
    };

    let mut index = HashMap::new();
    for row in rows.flatten() {
        if !row.0.trim().is_empty() {
            index.insert(row.0, row.1);
        }
    }
    index
}

pub fn session_should_import(meta: Option<&MiniMaxSessionMeta>) -> bool {
    let Some(meta) = meta else {
        return true;
    };
    if meta
        .visibility
        .as_deref()
        .is_some_and(|value| value.eq_ignore_ascii_case("hidden"))
    {
        return false;
    }
    if let Some(kind) = meta.session_kind.as_deref() {
        if matches!(
            kind.to_ascii_lowercase().as_str(),
            "task" | "peek" | "cron" | "channel"
        ) {
            return false;
        }
    }
    true
}

fn model_from_extra(extra: &str) -> Option<String> {
    let value: Value = serde_json::from_str(extra).ok()?;
    value
        .get("effectiveModel")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

fn nonempty(value: Option<String>) -> Option<String> {
    value
        .map(|item| item.trim().to_string())
        .filter(|item| !item.is_empty())
}
