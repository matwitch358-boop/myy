use rusqlite::{params, Connection};
use serde::Serialize;
use std::{
    fs,
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Manager, State};

const DEFAULT_TITLE: &str = "Новый диалог";
const MAX_CONTENT: usize = 100_000;

pub struct Db(pub Mutex<Connection>);

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Conversation {
    pub id: i64,
    pub title: String,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: i64,
    pub conversation_id: i64,
    pub role: String,
    pub content: String,
    pub created_at: i64,
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn err<E: ToString>(e: E) -> String {
    e.to_string()
}

pub fn init(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let dir = app.path().app_data_dir()?;
    fs::create_dir_all(&dir)?;
    let conn = Connection::open(dir.join("history.db"))?;
    conn.execute_batch(
        "PRAGMA foreign_keys = ON;
         CREATE TABLE IF NOT EXISTS conversations (
             id INTEGER PRIMARY KEY AUTOINCREMENT,
             title TEXT NOT NULL,
             created_at INTEGER NOT NULL,
             updated_at INTEGER NOT NULL
         );
         CREATE TABLE IF NOT EXISTS messages (
             id INTEGER PRIMARY KEY AUTOINCREMENT,
             conversation_id INTEGER NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
             role TEXT NOT NULL CHECK (role IN ('user','assistant')),
             content TEXT NOT NULL,
             created_at INTEGER NOT NULL
         );
         CREATE INDEX IF NOT EXISTS idx_messages_conv ON messages(conversation_id, id);",
    )?;
    app.manage(Db(Mutex::new(conn)));
    Ok(())
}

pub fn messages_of(db: &Db, conversation_id: i64) -> Result<Vec<Message>, String> {
    let conn = db.0.lock().map_err(err)?;
    let mut stmt = conn
        .prepare("SELECT id, conversation_id, role, content, created_at FROM messages WHERE conversation_id = ?1 ORDER BY id")
        .map_err(err)?;
    let rows = stmt
        .query_map(params![conversation_id], |r| {
            Ok(Message {
                id: r.get(0)?,
                conversation_id: r.get(1)?,
                role: r.get(2)?,
                content: r.get(3)?,
                created_at: r.get(4)?,
            })
        })
        .map_err(err)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(err)
}

pub fn insert(db: &Db, conversation_id: i64, role: &str, content: &str) -> Result<Message, String> {
    if role != "user" && role != "assistant" {
        return Err("недопустимая роль".into());
    }
    let content = content.trim();
    if content.is_empty() {
        return Err("пустое сообщение".into());
    }
    if content.chars().count() > MAX_CONTENT {
        return Err("сообщение слишком длинное".into());
    }
    let conn = db.0.lock().map_err(err)?;
    let ts = now();
    conn.execute(
        "INSERT INTO messages (conversation_id, role, content, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![conversation_id, role, content, ts],
    )
    .map_err(err)?;
    let id = conn.last_insert_rowid();
    let title: String = content.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(40).collect();
    conn.execute(
        "UPDATE conversations SET updated_at = ?1,
             title = CASE WHEN title = ?2 AND ?3 = 'user' THEN ?4 ELSE title END
         WHERE id = ?5",
        params![ts, DEFAULT_TITLE, role, title, conversation_id],
    )
    .map_err(err)?;
    Ok(Message { id, conversation_id, role: role.into(), content: content.into(), created_at: ts })
}

#[tauri::command]
pub fn list_conversations(db: State<Db>) -> Result<Vec<Conversation>, String> {
    let conn = db.0.lock().map_err(err)?;
    let mut stmt = conn
        .prepare("SELECT id, title, created_at, updated_at FROM conversations ORDER BY updated_at DESC, id DESC")
        .map_err(err)?;
    let rows = stmt
        .query_map([], |r| {
            Ok(Conversation { id: r.get(0)?, title: r.get(1)?, created_at: r.get(2)?, updated_at: r.get(3)? })
        })
        .map_err(err)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(err)
}

#[tauri::command]
pub fn create_conversation(db: State<Db>) -> Result<Conversation, String> {
    let conn = db.0.lock().map_err(err)?;
    let ts = now();
    conn.execute(
        "INSERT INTO conversations (title, created_at, updated_at) VALUES (?1, ?2, ?2)",
        params![DEFAULT_TITLE, ts],
    )
    .map_err(err)?;
    Ok(Conversation { id: conn.last_insert_rowid(), title: DEFAULT_TITLE.into(), created_at: ts, updated_at: ts })
}

#[tauri::command]
pub fn get_messages(db: State<Db>, conversation_id: i64) -> Result<Vec<Message>, String> {
    messages_of(&db, conversation_id)
}

#[tauri::command]
pub fn add_message(db: State<Db>, conversation_id: i64, role: String, content: String) -> Result<Message, String> {
    insert(&db, conversation_id, &role, &content)
}

#[tauri::command]
pub fn delete_conversation(db: State<Db>, id: i64) -> Result<(), String> {
    let conn = db.0.lock().map_err(err)?;
    conn.execute("DELETE FROM conversations WHERE id = ?1", params![id]).map_err(err)?;
    Ok(())
}

#[tauri::command]
pub fn clear_history(db: State<Db>) -> Result<(), String> {
    let conn = db.0.lock().map_err(err)?;
    conn.execute("DELETE FROM conversations", []).map_err(err)?;
    Ok(())
}
