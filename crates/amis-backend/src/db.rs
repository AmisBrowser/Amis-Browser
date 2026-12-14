use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Map, Value};

use crate::util::now_iso;

pub fn open(path: &Path) -> Result<Connection, String> {
    let conn = Connection::open(path).map_err(|e| format!("open db: {e}"))?;
    conn.execute_batch(
        "PRAGMA journal_mode=WAL;
         PRAGMA synchronous=NORMAL;
         CREATE TABLE IF NOT EXISTS settings(
             key TEXT PRIMARY KEY,
             value TEXT NOT NULL
         );
         CREATE TABLE IF NOT EXISTS history(
             id INTEGER PRIMARY KEY AUTOINCREMENT,
             url TEXT NOT NULL UNIQUE,
             title TEXT,
             visited_at TEXT NOT NULL,
             visit_count INTEGER NOT NULL DEFAULT 1
         );
         CREATE INDEX IF NOT EXISTS history_visited ON history(visited_at DESC);
         CREATE TABLE IF NOT EXISTS bookmarks(
             id INTEGER PRIMARY KEY AUTOINCREMENT,
             url TEXT NOT NULL UNIQUE,
             title TEXT,
             created_at TEXT NOT NULL
         );
         CREATE TABLE IF NOT EXISTS searches(
             id INTEGER PRIMARY KEY AUTOINCREMENT,
             query TEXT NOT NULL,
             created_at TEXT NOT NULL
         );
         CREATE TABLE IF NOT EXISTS telemetry(
             id INTEGER PRIMARY KEY AUTOINCREMENT,
             event TEXT NOT NULL,
             data TEXT,
             created_at TEXT NOT NULL
         );",
    )
    .map_err(|e| format!("init db: {e}"))?;

    for (key, value) in [
        ("telemetry.enabled", "false"),
        ("moderation.endpoint", ""),
        ("store.catalog.version", "1"),
        ("backend.version", env!("CARGO_PKG_VERSION")),
    ] {
        conn.execute(
            "INSERT OR IGNORE INTO settings(key, value) VALUES(?1, ?2)",
            params![key, value],
        )
        .map_err(|e| format!("seed setting: {e}"))?;
    }
    Ok(conn)
}

pub fn settings(conn: &Connection) -> Result<Value, String> {
    let mut stmt = conn
        .prepare("SELECT key, value FROM settings ORDER BY key")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(|e| e.to_string())?;
    let mut map = Map::new();
    for row in rows {
        let (key, value) = row.map_err(|e| e.to_string())?;
        map.insert(key, Value::String(value));
    }
    Ok(Value::Object(map))
}

pub fn get_setting(conn: &Connection, key: &str) -> Result<Option<String>, String> {
    conn.query_row(
        "SELECT value FROM settings WHERE key = ?1",
        params![key],
        |row| row.get::<_, String>(0),
    )
    .optional()
    .map_err(|e| e.to_string())
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> Result<(), String> {
    conn.execute(
        "INSERT INTO settings(key, value) VALUES(?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn add_history(conn: &Connection, url: &str, title: &str) -> Result<(), String> {
    conn.execute(
        "INSERT INTO history(url, title, visited_at, visit_count)
         VALUES(?1, ?2, ?3, 1)
         ON CONFLICT(url) DO UPDATE SET
             title = CASE WHEN excluded.title <> '' THEN excluded.title ELSE history.title END,
             visited_at = excluded.visited_at,
             visit_count = history.visit_count + 1",
        params![url, title, now_iso()],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn history(conn: &Connection, query: &str, limit: i64) -> Result<Value, String> {
    let like = format!("%{}%", query);
    let mut stmt = conn
        .prepare(
            "SELECT id, url, title, visited_at, visit_count
             FROM history
             WHERE (?1 = '' OR url LIKE ?2 OR COALESCE(title,'') LIKE ?2)
             ORDER BY visited_at DESC
             LIMIT ?3",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![query, like, limit], |row| {
            Ok(json!({
                "id": row.get::<_, i64>(0)?,
                "url": row.get::<_, String>(1)?,
                "title": row.get::<_, Option<String>>(2)?.unwrap_or_default(),
                "visited_at": row.get::<_, String>(3)?,
                "visit_count": row.get::<_, i64>(4)?,
            }))
        })
        .map_err(|e| e.to_string())?;
    let mut items = Vec::new();
    for row in rows {
        items.push(row.map_err(|e| e.to_string())?);
    }
    Ok(Value::Array(items))
}

pub fn clear_history(conn: &Connection) -> Result<usize, String> {
    conn.execute("DELETE FROM history", [])
        .map_err(|e| e.to_string())
}

pub fn add_bookmark(conn: &Connection, url: &str, title: &str) -> Result<(), String> {
    conn.execute(
        "INSERT INTO bookmarks(url, title, created_at) VALUES(?1, ?2, ?3)
         ON CONFLICT(url) DO UPDATE SET
             title = CASE WHEN excluded.title <> '' THEN excluded.title ELSE bookmarks.title END",
        params![url, title, now_iso()],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn bookmarks(conn: &Connection) -> Result<Value, String> {
    let mut stmt = conn
        .prepare("SELECT id, url, title, created_at FROM bookmarks ORDER BY created_at DESC")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |row| {
            Ok(json!({
                "id": row.get::<_, i64>(0)?,
                "url": row.get::<_, String>(1)?,
                "title": row.get::<_, Option<String>>(2)?.unwrap_or_default(),
                "created_at": row.get::<_, String>(3)?,
            }))
        })
        .map_err(|e| e.to_string())?;
    let mut items = Vec::new();
    for row in rows {
        items.push(row.map_err(|e| e.to_string())?);
    }
    Ok(Value::Array(items))
}

pub fn remove_bookmark(conn: &Connection, id: Option<i64>) -> Result<usize, String> {
    match id {
        Some(id) => conn
            .execute("DELETE FROM bookmarks WHERE id = ?1", params![id])
            .map_err(|e| e.to_string()),
        None => conn
            .execute("DELETE FROM bookmarks", [])
            .map_err(|e| e.to_string()),
    }
}

pub fn add_search(conn: &Connection, query: &str) -> Result<(), String> {
    conn.execute(
        "INSERT INTO searches(query, created_at) VALUES(?1, ?2)",
        params![query, now_iso()],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn suggestions(conn: &Connection, query: &str, limit: i64) -> Result<Value, String> {
    let like = format!("%{}%", query);
    let mut out: Vec<Value> = Vec::new();
    let mut stmt = conn
        .prepare(
            "SELECT url, COALESCE(title,''), visit_count FROM history
             WHERE url LIKE ?1 OR COALESCE(title,'') LIKE ?1
             ORDER BY visit_count DESC, visited_at DESC LIMIT ?2",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![like, limit], |row| {
            Ok(json!({
                "url": row.get::<_, String>(0)?,
                "title": row.get::<_, String>(1)?,
                "source": "history",
                "score": row.get::<_, i64>(2)?,
            }))
        })
        .map_err(|e| e.to_string())?;
    for row in rows {
        out.push(row.map_err(|e| e.to_string())?);
    }
    let mut stmt = conn
        .prepare(
            "SELECT url, COALESCE(title,'') FROM bookmarks
             WHERE url LIKE ?1 OR COALESCE(title,'') LIKE ?1
             ORDER BY created_at DESC LIMIT ?2",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![like, limit], |row| {
            Ok(json!({
                "url": row.get::<_, String>(0)?,
                "title": row.get::<_, String>(1)?,
                "source": "bookmark",
                "score": 1000,
            }))
        })
        .map_err(|e| e.to_string())?;
    for row in rows {
        let value = row.map_err(|e| e.to_string())?;
        let url = value["url"].as_str().unwrap_or("").to_string();
        if !out.iter().any(|item| item["url"] == url) {
            out.push(value);
        }
    }
    out.sort_by(|a, b| b["score"].as_i64().unwrap_or(0).cmp(&a["score"].as_i64().unwrap_or(0)));
    out.truncate(limit as usize);
    Ok(Value::Array(out))
}

pub fn add_telemetry(conn: &Connection, event: &str, data: &Value) -> Result<(), String> {
    conn.execute(
        "INSERT INTO telemetry(event, data, created_at) VALUES(?1, ?2, ?3)",
        params![event, data.to_string(), now_iso()],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn telemetry_count(conn: &Connection) -> Result<i64, String> {
    conn.query_row("SELECT COUNT(*) FROM telemetry", [], |row| row.get(0))
        .map_err(|e| e.to_string())
}
