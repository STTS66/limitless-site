use anyhow::{anyhow, Context, Result};
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use uuid::Uuid;

use crate::models::{ChatDetail, ChatMessage, ChatSummary, UserSettings};

const DEFAULT_MODEL: &str = "gemini-2.5-flash";

pub fn init_schema(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS tokens (
            token TEXT PRIMARY KEY,
            telegram_user_id TEXT UNIQUE,
            label TEXT,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS chats (
            id TEXT PRIMARY KEY,
            token TEXT NOT NULL,
            title TEXT NOT NULL,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL,
            FOREIGN KEY (token) REFERENCES tokens(token)
        );

        CREATE TABLE IF NOT EXISTS messages (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            chat_id TEXT NOT NULL,
            role TEXT NOT NULL,
            content TEXT NOT NULL,
            created_at TEXT NOT NULL,
            FOREIGN KEY (chat_id) REFERENCES chats(id)
        );

        CREATE TABLE IF NOT EXISTS settings (
            token TEXT PRIMARY KEY,
            gemini_api_key TEXT NOT NULL DEFAULT '',
            model TEXT NOT NULL DEFAULT 'gemini-2.5-flash',
            updated_at TEXT NOT NULL,
            FOREIGN KEY (token) REFERENCES tokens(token)
        );
        "#,
    )?;

    Ok(())
}

pub fn token_exists(conn: &Connection, token: &str) -> Result<bool> {
    let exists = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM tokens WHERE token = ?1)",
            [token],
            |row| row.get::<_, i64>(0),
        )
        .context("failed to validate token")?;

    Ok(exists == 1)
}

pub fn ensure_token_exists(conn: &Connection, token: &str) -> Result<()> {
    if token_exists(conn, token)? {
        ensure_settings_record(conn, token)?;
        return Ok(());
    }

    Err(anyhow!("token not found"))
}

pub fn ensure_settings_record(conn: &Connection, token: &str) -> Result<()> {
    let now = Utc::now().to_rfc3339();

    conn.execute(
        r#"
        INSERT INTO settings (token, gemini_api_key, model, updated_at)
        VALUES (?1, '', ?2, ?3)
        ON CONFLICT(token) DO NOTHING
        "#,
        params![token, DEFAULT_MODEL, now],
    )?;

    Ok(())
}

pub fn list_chats(conn: &Connection, token: &str) -> Result<Vec<ChatSummary>> {
    let mut stmt = conn.prepare(
        r#"
        SELECT id, title, created_at, updated_at
        FROM chats
        WHERE token = ?1
        ORDER BY updated_at DESC
        "#,
    )?;

    let rows = stmt.query_map([token], |row| {
        Ok(ChatSummary {
            id: row.get(0)?,
            title: row.get(1)?,
            created_at: row.get(2)?,
            updated_at: row.get(3)?,
        })
    })?;

    rows.collect::<std::result::Result<Vec<_>, _>>()
        .context("failed to list chats")
}

pub fn get_settings(conn: &Connection, token: &str) -> Result<UserSettings> {
    ensure_settings_record(conn, token)?;

    conn.query_row(
        r#"
        SELECT gemini_api_key, model
        FROM settings
        WHERE token = ?1
        "#,
        [token],
        |row| {
            let gemini_api_key: String = row.get(0)?;
            let model: String = row.get(1)?;
            Ok(UserSettings {
                configured: !gemini_api_key.trim().is_empty(),
                gemini_api_key,
                model,
            })
        },
    )
    .context("failed to read settings")
}

pub fn update_settings(
    conn: &Connection,
    token: &str,
    gemini_api_key: &str,
    model: &str,
) -> Result<UserSettings> {
    ensure_token_exists(conn, token)?;

    let clean_model = if model.trim().is_empty() {
        DEFAULT_MODEL.to_string()
    } else {
        model.trim().to_string()
    };

    conn.execute(
        r#"
        INSERT INTO settings (token, gemini_api_key, model, updated_at)
        VALUES (?1, ?2, ?3, ?4)
        ON CONFLICT(token) DO UPDATE SET
            gemini_api_key = excluded.gemini_api_key,
            model = excluded.model,
            updated_at = excluded.updated_at
        "#,
        params![
            token,
            gemini_api_key.trim(),
            clean_model,
            Utc::now().to_rfc3339()
        ],
    )?;

    get_settings(conn, token)
}

pub fn create_chat(conn: &Connection, token: &str, title: Option<&str>) -> Result<ChatDetail> {
    ensure_token_exists(conn, token)?;

    let now = Utc::now().to_rfc3339();
    let chat_id = Uuid::new_v4().to_string();
    let title = title
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("Новый чат");

    conn.execute(
        r#"
        INSERT INTO chats (id, token, title, created_at, updated_at)
        VALUES (?1, ?2, ?3, ?4, ?5)
        "#,
        params![chat_id, token, title, now, now],
    )?;

    get_chat_detail(conn, token, &chat_id)
}

pub fn get_chat_detail(conn: &Connection, token: &str, chat_id: &str) -> Result<ChatDetail> {
    let chat = conn
        .query_row(
            r#"
            SELECT id, title, created_at, updated_at
            FROM chats
            WHERE id = ?1 AND token = ?2
            "#,
            params![chat_id, token],
            |row| {
                Ok(ChatSummary {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    created_at: row.get(2)?,
                    updated_at: row.get(3)?,
                })
            },
        )
        .optional()?
        .ok_or_else(|| anyhow!("chat not found"))?;

    let messages = get_messages(conn, chat_id)?;

    Ok(ChatDetail {
        id: chat.id,
        title: chat.title,
        created_at: chat.created_at,
        updated_at: chat.updated_at,
        messages,
    })
}

pub fn ensure_chat_owner(conn: &Connection, token: &str, chat_id: &str) -> Result<()> {
    let exists = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM chats WHERE id = ?1 AND token = ?2)",
        params![chat_id, token],
        |row| row.get::<_, i64>(0),
    )?;

    if exists == 1 {
        Ok(())
    } else {
        Err(anyhow!("chat not found"))
    }
}

pub fn get_messages(conn: &Connection, chat_id: &str) -> Result<Vec<ChatMessage>> {
    let mut stmt = conn.prepare(
        r#"
        SELECT id, role, content, created_at
        FROM messages
        WHERE chat_id = ?1
        ORDER BY id ASC
        "#,
    )?;

    let rows = stmt.query_map([chat_id], |row| {
        Ok(ChatMessage {
            id: row.get(0)?,
            role: row.get(1)?,
            content: row.get(2)?,
            created_at: row.get(3)?,
        })
    })?;

    rows.collect::<std::result::Result<Vec<_>, _>>()
        .context("failed to read messages")
}

pub fn add_message(conn: &Connection, chat_id: &str, role: &str, content: &str) -> Result<()> {
    conn.execute(
        r#"
        INSERT INTO messages (chat_id, role, content, created_at)
        VALUES (?1, ?2, ?3, ?4)
        "#,
        params![chat_id, role, content.trim(), Utc::now().to_rfc3339()],
    )?;

    conn.execute(
        "UPDATE chats SET updated_at = ?2 WHERE id = ?1",
        params![chat_id, Utc::now().to_rfc3339()],
    )?;

    maybe_refresh_title(conn, chat_id)?;

    Ok(())
}

pub fn maybe_refresh_title(conn: &Connection, chat_id: &str) -> Result<()> {
    let current_title: String = conn.query_row(
        "SELECT title FROM chats WHERE id = ?1",
        [chat_id],
        |row| row.get(0),
    )?;

    if current_title != "Новый чат" {
        return Ok(());
    }

    let first_user_message = conn
        .query_row(
            r#"
            SELECT content
            FROM messages
            WHERE chat_id = ?1 AND role = 'user'
            ORDER BY id ASC
            LIMIT 1
            "#,
            [chat_id],
            |row| row.get::<_, String>(0),
        )
        .optional()?;

    if let Some(content) = first_user_message {
        let normalized = content
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(42)
            .collect::<String>();

        if !normalized.is_empty() {
            let title = if normalized.chars().count() >= 42 {
                format!("{normalized}…")
            } else {
                normalized
            };

            conn.execute(
                "UPDATE chats SET title = ?2 WHERE id = ?1",
                params![chat_id, title],
            )?;
        }
    }

    Ok(())
}
