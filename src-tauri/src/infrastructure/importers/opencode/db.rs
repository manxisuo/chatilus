use crate::error::{AppError, AppResult};
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags, Row};
use serde_json::Value;

use super::resolve::resolve_opencode_db;

#[derive(Debug, Clone)]
pub struct OpenCodeSessionRecord {
    pub id: String,
    pub title: String,
    pub directory: String,
    pub project_id: Option<String>,
    pub agent: Option<String>,
    pub model: Option<String>,
    pub time_created: i64,
    pub time_updated: i64,
}

#[derive(Debug, Clone)]
pub struct OpenCodeMessageRecord {
    pub id: String,
    pub session_id: String,
    pub time_created: i64,
    pub data: Value,
}

#[derive(Debug, Clone)]
pub struct OpenCodePartRecord {
    pub id: String,
    pub message_id: String,
    pub time_created: i64,
    pub data: Value,
}

pub fn open_opencode_db(input: &Path) -> AppResult<(Connection, PathBuf)> {
    let db_path = resolve_opencode_db(input)
        .ok_or_else(|| format!("未找到 OpenCode 数据库: {}", input.display()))?;
    let uri = format!(
        "file:{}?mode=ro",
        db_path.to_string_lossy().replace('\\', "/")
    );
    let conn = Connection::open_with_flags(
        uri,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
    )
    .map_err(|e| format!("无法以只读方式打开 OpenCode 数据库 {}: {e}", db_path.display()))?;
    Ok((conn, db_path))
}

pub fn list_sessions(conn: &Connection) -> AppResult<Vec<OpenCodeSessionRecord>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, title, directory, project_id, agent, model, time_created, time_updated
             FROM session
             ORDER BY time_updated DESC",
        )
        .map_err(|e| AppError::Msg(format!("查询 OpenCode 会话列表失败: {e}")))?;

    let rows = stmt
        .query_map([], map_session_row)
        .map_err(|e| AppError::Msg(format!("读取 OpenCode 会话列表失败: {e}")))?;

    let mut sessions = Vec::new();
    for row in rows {
        sessions.push(row.map_err(|e| AppError::Msg(format!("解析 OpenCode 会话行失败: {e}")))?);
    }
    Ok(sessions)
}

pub fn list_messages_for_session(
    conn: &Connection,
    session_id: &str,
) -> AppResult<Vec<OpenCodeMessageRecord>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, session_id, time_created, data
             FROM message
             WHERE session_id = ?1
             ORDER BY time_created ASC, id ASC",
        )
        .map_err(|e| AppError::Msg(format!("查询 OpenCode 消息失败: {e}")))?;

    let rows = stmt
        .query_map([session_id], map_message_row)
        .map_err(|e| AppError::Msg(format!("读取 OpenCode 消息失败: {e}")))?;

    let mut messages = Vec::new();
    for row in rows {
        messages.push(row.map_err(|e| AppError::Msg(format!("解析 OpenCode 消息行失败: {e}")))?);
    }
    Ok(messages)
}

pub fn list_parts_for_message(
    conn: &Connection,
    message_id: &str,
) -> AppResult<Vec<OpenCodePartRecord>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, message_id, time_created, data
             FROM part
             WHERE message_id = ?1
             ORDER BY time_created ASC, id ASC",
        )
        .map_err(|e| AppError::Msg(format!("查询 OpenCode part 失败: {e}")))?;

    let rows = stmt
        .query_map([message_id], map_part_row)
        .map_err(|e| AppError::Msg(format!("读取 OpenCode part 失败: {e}")))?;

    let mut parts = Vec::new();
    for row in rows {
        parts.push(row.map_err(|e| AppError::Msg(format!("解析 OpenCode part 行失败: {e}")))?);
    }
    Ok(parts)
}

fn map_session_row(row: &Row<'_>) -> rusqlite::Result<OpenCodeSessionRecord> {
    Ok(OpenCodeSessionRecord {
        id: row.get(0)?,
        title: row.get(1)?,
        directory: row.get(2)?,
        project_id: row.get(3)?,
        agent: row.get(4)?,
        model: row.get(5)?,
        time_created: row.get(6)?,
        time_updated: row.get(7)?,
    })
}

fn map_message_row(row: &Row<'_>) -> rusqlite::Result<OpenCodeMessageRecord> {
    let data_raw: String = row.get(3)?;
    let data = serde_json::from_str(&data_raw).unwrap_or(Value::Object(Default::default()));
    Ok(OpenCodeMessageRecord {
        id: row.get(0)?,
        session_id: row.get(1)?,
        time_created: row.get(2)?,
        data,
    })
}

fn map_part_row(row: &Row<'_>) -> rusqlite::Result<OpenCodePartRecord> {
    let data_raw: String = row.get(3)?;
    let data = serde_json::from_str(&data_raw).unwrap_or(Value::Object(Default::default()));
    Ok(OpenCodePartRecord {
        id: row.get(0)?,
        message_id: row.get(1)?,
        time_created: row.get(2)?,
        data,
    })
}
