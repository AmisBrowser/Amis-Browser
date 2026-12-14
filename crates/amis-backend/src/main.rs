#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Amis Browser Rust backend.
//!
//! Local-only HTTP/JSON service used by the browser chrome (IPC) and by the
//! extension store. It owns: the AMO catalog cache, XPI download/validation,
//! custom extension packaging, the moderation queue, SQLite storage
//! (settings/history/bookmarks/search/telemetry), logging, crash reports and
//! the adblock-rust filtering engine.

mod adblock;
mod custom;
mod db;
mod store;
mod util;

use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tiny_http::{Header, Method, Request, Response, Server, StatusCode};

use crate::adblock::Adblock;
use crate::util::{ensure_dir, now_iso, truncate_utf8};

const TOO_LARGE: &str = "payload too large";
const MAX_LOG_BYTES: u64 = 32 * 1024 * 1024;

struct Logger {
    file: Mutex<std::fs::File>,
}

static LOGGER: OnceLock<Logger> = OnceLock::new();
static PANIC_DIR: OnceLock<PathBuf> = OnceLock::new();

fn log(level: &str, message: &str) {
    let level = match level {
        "ERROR" | "WARN" | "INFO" | "DEBUG" | "PANIC" => level,
        _ => "INFO",
    };
    let clean = message.replace(['\r', '\n'], " ");
    let limit = if level == "PANIC" { 64 * 1024 } else { 4096 };
    let line = format!(
        "[{}] [{level}] {}\n",
        now_iso(),
        truncate_utf8(&clean, limit)
    );
    eprint!("{line}");
    if let Some(logger) = LOGGER.get() {
        if let Ok(mut file) = logger.file.lock() {
            if file.metadata().map(|m| m.len() < MAX_LOG_BYTES).unwrap_or(true) {
                let _ = file.write_all(line.as_bytes());
                let _ = file.flush();
            }
        }
    }
}

struct State {
    data_dir: PathBuf,
    db: Mutex<rusqlite::Connection>,
    adblock: Mutex<Adblock>,
    client: reqwest::blocking::Client,
    port: u16,
    started: Instant,
    token: String,
    rate: Mutex<std::collections::HashMap<String, (Instant, u32)>>,
    expensive: Mutex<std::collections::HashMap<String, (Instant, u32)>>,
}

fn default_data_dir() -> PathBuf {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        PathBuf::from(local).join("AmisBrowser").join("data")
    } else {
        PathBuf::from(".").join("amis-data")
    }
}

#[cfg(windows)]
fn process_alive(pid: u32) -> bool {
    use winapi::um::handleapi::CloseHandle;
    use winapi::um::processthreadsapi::{GetExitCodeProcess, OpenProcess};
    use winapi::um::winnt::PROCESS_QUERY_LIMITED_INFORMATION;
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return false;
        }
        let mut code = 0u32;
        let ok = GetExitCodeProcess(handle, &mut code);
        CloseHandle(handle);
        ok != 0 && code == 259 // STILL_ACTIVE
    }
}

#[cfg(not(windows))]
fn process_alive(_pid: u32) -> bool {
    true
}

fn cors_headers(origin: Option<&str>) -> Vec<Header> {
    let allow_origin = match origin {
        Some(o) if o == "null" || o.starts_with("chrome://") || o.starts_with("moz-extension://") || o.starts_with("http://127.0.0.1:") || o.starts_with("http://localhost:") => o,
        _ => "null",
    };
    [
        ("Access-Control-Allow-Origin", allow_origin),
        ("Access-Control-Allow-Methods", "GET, POST, PUT, DELETE, OPTIONS"),
        ("Access-Control-Allow-Headers", "Content-Type, Accept, X-Amis-Token"),
        ("Access-Control-Max-Age", "86400"),
        ("Cache-Control", "no-store"),
    ]
    .iter()
    .filter_map(|(name, value)| Header::from_bytes(name.as_bytes(), value.as_bytes()).ok())
    .collect()
}

fn respond_json(request: Request, status: u16, value: Value) {
    let origin = request.headers().iter().find(|h| h.field.equiv("Origin")).map(|h| h.value.as_str().to_string());
    let body = serde_json::to_vec(&value).unwrap_or_else(|_| b"{\"error\":\"json\"}".to_vec());
    let mut response = Response::from_data(body).with_status_code(StatusCode(status));
    if let Ok(header) = Header::from_bytes(
        b"Content-Type".as_slice(),
        b"application/json; charset=utf-8".as_slice(),
    ) {
        response.add_header(header);
    }
    for header in cors_headers(origin.as_deref()) {
        response.add_header(header);
    }
    let _ = request.respond(response);
}

fn respond_empty(request: Request) {
    let origin = request.headers().iter().find(|h| h.field.equiv("Origin")).map(|h| h.value.as_str().to_string());
    let mut response = Response::empty(StatusCode(204));
    for header in cors_headers(origin.as_deref()) {
        response.add_header(header);
    }
    let _ = request.respond(response);
}

fn read_body(request: &mut Request, max_bytes: u64) -> Result<Value, String> {
    if let Some(length) = request
        .headers()
        .iter()
        .find(|h| h.field.equiv("Content-Length"))
        .and_then(|h| h.value.as_str().parse::<u64>().ok())
    {
        if length > max_bytes {
            return Err(TOO_LARGE.to_string());
        }
    }
    let mut body = String::new();
    request
        .as_reader()
        .take(max_bytes.saturating_add(1))
        .read_to_string(&mut body)
        .map_err(|e| format!("body: {e}"))?;
    if body.len() as u64 > max_bytes {
        return Err(TOO_LARGE.to_string());
    }
    if body.trim().is_empty() {
        return Ok(json!({}));
    }
    serde_json::from_str(&body).map_err(|e| format!("JSON: {e}"))
}

fn allowed_host(host: &str, port: u16) -> bool {
    let Some((name, raw_port)) = host.rsplit_once(':') else {
        return false;
    };
    let Ok(parsed_port) = raw_port.parse::<u16>() else {
        return false;
    };
    if parsed_port != port {
        return false;
    }
    matches!(name, "127.0.0.1" | "localhost")
}

fn limited(map: &mut HashMap<String, (Instant, u32)>, key: String, limit: u32, window: Duration) -> bool {
    let now = Instant::now();
    let entry = map.entry(key).or_insert((now, 0));
    if now.duration_since(entry.0) > window {
        *entry = (now, 0);
    }
    entry.1 += 1;
    entry.1 > limit
}

fn allowed_setting_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 128
        && !key.contains("..")
        && key
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'))
}

fn allowed_xpi_path(data_dir: &std::path::Path, raw: &str) -> Option<PathBuf> {
    let candidate = std::path::Path::new(raw);
    if !candidate.is_absolute() {
        return None;
    }
    for root in [
        data_dir.join("store").join("xpi"),
        data_dir.join("custom"),
        data_dir.join("moderation"),
    ] {
        if crate::util::path_within(&root, candidate) {
            return Some(candidate.to_path_buf());
        }
    }
    None
}

fn query_map(query: &str) -> HashMap<String, String> {
    url::form_urlencoded::parse(query.as_bytes())
        .into_owned()
        .collect()
}

fn db_error(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn handle(mut request: Request, state: Arc<State>) {
    let method = request.method().clone();
    let url = request.url().to_string();
    let (path, query) = match url.split_once('?') {
        Some((path, query)) => (path, query),
        None => (url.as_str(), ""),
    };
    let params = query_map(query);

    if method == Method::Options {
        respond_empty(request);
        return;
    }

    let ip = request
        .remote_addr()
        .map(|a| a.ip().to_string())
        .unwrap_or_else(|| "unknown".into());
    {
        let mut rate = state.rate.lock().unwrap_or_else(|e| e.into_inner());
        if rate.len() > 256 {
            rate.retain(|_, (when, _)| when.elapsed() < Duration::from_secs(10));
        }
        if limited(&mut rate, ip.clone(), 60, Duration::from_secs(1)) {
            respond_json(request, 429, json!({ "error": "rate limit" }));
            return;
        }
    }
    let expensive_route = matches!(
        path,
        "/download" | "/moderation" | "/adblock/update" | "/catalog"
    );
    if expensive_route {
        let mut rate = state.expensive.lock().unwrap_or_else(|e| e.into_inner());
        if rate.len() > 256 {
            rate.retain(|_, (when, _)| when.elapsed() < Duration::from_secs(120));
        }
        let window = if path == "/catalog" { 60 } else { 20 };
        if limited(&mut rate, format!("{ip}|{path}"), 10, Duration::from_secs(window)) {
            respond_json(request, 429, json!({ "error": "rate limit" }));
            return;
        }
    }

    let origin = request
        .headers()
        .iter()
        .find(|h| h.field.equiv("Origin"))
        .map(|h| h.value.as_str().to_string());
    let host = request
        .headers()
        .iter()
        .find(|h| h.field.equiv("Host"))
        .map(|h| h.value.as_str().to_string())
        .unwrap_or_default();
    if !allowed_host(&host, state.port) {
        respond_json(request, 403, json!({ "error": "forbidden host" }));
        return;
    }
    if let Some(ref o) = origin {
        let loopback_origin = o == &format!("http://127.0.0.1:{}", state.port)
            || o == &format!("http://localhost:{}", state.port);
        let ok_origin = o == "null"
            || o.starts_with("chrome://")
            || o.starts_with("moz-extension://")
            || loopback_origin;
        if !ok_origin {
            respond_json(request, 403, json!({ "error": "forbidden origin" }));
            return;
        }
    }
    let token_ok = request
        .headers()
        .iter()
        .find(|h| h.field.equiv("X-Amis-Token"))
        .map(|h| {
            let supplied = h.value.as_str().as_bytes();
            let expected = state.token.as_bytes();
            supplied.len() == expected.len()
                && supplied
                    .iter()
                    .zip(expected)
                    .fold(0u8, |acc, (a, b)| acc | (a ^ b))
                    == 0
        })
        .unwrap_or(false);
    if !token_ok {
        respond_json(request, 401, json!({ "error": "missing or invalid token" }));
        return;
    }

    if method == Method::Post && path == "/shutdown" {
        respond_json(
            request,
            200,
            json!({ "ok": true, "message": "shutting down" }),
        );
        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_millis(150));
            std::process::exit(0);
        });
        return;
    }

    let result: Result<Value, String> = (|| {
        match (&method, path) {
            (Method::Get, "/health") => {
                let conn = state.db.lock().map_err(db_error)?;
                let telemetry = db::telemetry_count(&conn).unwrap_or(0);
                drop(conn);
                let adblock = state.adblock.lock().map_err(db_error)?;
                Ok(json!({
                    "ok": true,
                    "service": "amis-backend",
                    "version": env!("CARGO_PKG_VERSION"),
                    "port": state.port,
                    "pid": std::process::id(),
                    "uptime_secs": state.started.elapsed().as_secs(),
                    "telemetry_events": telemetry,
                    "adblock": adblock.status(),
                }))
            }
            (Method::Get, "/catalog") => {
                let q = params.get("q").map(|v| truncate_utf8(v, 128).to_string()).unwrap_or_default();
                let tag = params
                    .get("tag")
                    .map(|v| truncate_utf8(v, 32).to_string())
                    .unwrap_or_else(|| "all".into());
                store::catalog(&state.client, &state.data_dir, &q, &tag)
            }
            (Method::Get, "/catalog/curated") => Ok(json!({
                "items": store::curated(),
                "source": "amis",
                "cached": true,
            })),
            (Method::Post, "/download") => {
                let body = read_body(&mut request, 64 * 1024)?;
                let slug = body["slug"].as_str().ok_or("slug is required")?;
                if slug.len() > 128 {
                    return Err("slug too long".into());
                }
                store::download(&state.client, &state.data_dir, slug)
            }
            (Method::Post, "/xpi/validate") => {
                let body = read_body(&mut request, 64 * 1024)?;
                let path = body["path"].as_str().ok_or("path is required")?;
                let path = allowed_xpi_path(&state.data_dir, path)
                    .ok_or("path outside the extension directories")?;
                store::validate_xpi_file(&path)
            }
            (Method::Post, "/custom") => {
                let body = read_body(&mut request, 1024 * 1024)?;
                let text = match &body["manifest"] {
                    Value::String(text) => text.clone(),
                    Value::Null => return Err("manifest is required".into()),
                    other => other.to_string(),
                };
                custom::save_manifest(&state.data_dir, &text)
            }
            (Method::Get, "/custom") => custom::list_custom(&state.data_dir),
            (Method::Post, "/moderation") => {
                let body = read_body(&mut request, 160 * 1024 * 1024)?;
                let payload: custom::SubmitPayload =
                    serde_json::from_value(body).map_err(|e| format!("форма: {e}"))?;
                let conn = state.db.lock().map_err(db_error)?;
                let endpoint = db::get_setting(&conn, "moderation.endpoint")
                    .map_err(db_error)?
                    .unwrap_or_default();
                drop(conn);
                custom::submit(&state.data_dir, &state.client, &endpoint, &payload)
            }
            (Method::Get, "/moderation") => custom::list_queue(&state.data_dir),
            (Method::Post, "/moderation/status") => {
                let body = read_body(&mut request, 2 * 1024 * 1024)?;
                let id = body["id"].as_str().ok_or("id is required")?;
                let status = body["status"].as_str().ok_or("status is required")?;
                custom::set_status(&state.data_dir, id, status)
            }
            (Method::Get, "/history") => {
                let conn = state.db.lock().map_err(db_error)?;
                let q = params.get("q").cloned().unwrap_or_default();
                let limit = params
                    .get("limit")
                    .and_then(|value| value.parse::<i64>().ok())
                    .unwrap_or(100)
                    .clamp(1, 1000);
                db::history(&conn, &q, limit)
            }
            (Method::Post, "/history") => {
                let body = read_body(&mut request, 64 * 1024)?;
                let url = body["url"].as_str().ok_or("url is required")?;
                if !crate::util::valid_nav_url(url) {
                    return Err("unsupported URL".into());
                }
                let title = truncate_utf8(body["title"].as_str().unwrap_or(""), 512);
                let conn = state.db.lock().map_err(db_error)?;
                db::add_history(&conn, url, title)?;
                Ok(json!({ "ok": true }))
            }
            (Method::Delete, "/history") => {
                let conn = state.db.lock().map_err(db_error)?;
                let removed = db::clear_history(&conn)?;
                Ok(json!({ "ok": true, "removed": removed }))
            }
            (Method::Get, "/bookmarks") => {
                let conn = state.db.lock().map_err(db_error)?;
                db::bookmarks(&conn)
            }
            (Method::Post, "/bookmarks") => {
                let body = read_body(&mut request, 64 * 1024)?;
                let url = body["url"].as_str().ok_or("url is required")?;
                if !crate::util::valid_nav_url(url) {
                    return Err("unsupported URL".into());
                }
                let title = truncate_utf8(body["title"].as_str().unwrap_or(""), 512);
                let conn = state.db.lock().map_err(db_error)?;
                db::add_bookmark(&conn, url, title)?;
                Ok(json!({ "ok": true }))
            }
            (Method::Delete, "/bookmarks") => {
                let id = params.get("id").and_then(|value| value.parse::<i64>().ok());
                let conn = state.db.lock().map_err(db_error)?;
                let removed = db::remove_bookmark(&conn, id)?;
                Ok(json!({ "ok": true, "removed": removed }))
            }
            (Method::Get, "/settings") => {
                let conn = state.db.lock().map_err(db_error)?;
                db::settings(&conn)
            }
            (Method::Get, "/settings/get") => {
                let key = params.get("key").ok_or("key is required")?;
                if !allowed_setting_key(key) {
                    return Err("invalid setting key".into());
                }
                let conn = state.db.lock().map_err(db_error)?;
                let value = db::get_setting(&conn, key).map_err(db_error)?;
                Ok(json!({ "key": key, "value": value }))
            }
            (Method::Post, "/settings") => {
                let body = read_body(&mut request, 128 * 1024)?;
                let key = body["key"].as_str().ok_or("key is required")?;
                if !allowed_setting_key(key) {
                    return Err("invalid setting key".into());
                }
                let value = match &body["value"] {
                    Value::String(text) => truncate_utf8(text, 64 * 1024).to_string(),
                    Value::Null => String::new(),
                    other => truncate_utf8(&other.to_string(), 64 * 1024).to_string(),
                };
                let conn = state.db.lock().map_err(db_error)?;
                db::set_setting(&conn, key, &value)?;
                Ok(json!({ "ok": true, "key": key, "value": value }))
            }
            (Method::Post, "/search") => {
                let body = read_body(&mut request, 64 * 1024)?;
                let query = truncate_utf8(body["query"].as_str().unwrap_or("").trim(), 256);
                if query.is_empty() {
                    return Ok(json!({ "suggestions": [] }));
                }
                let conn = state.db.lock().map_err(db_error)?;
                db::add_search(&conn, query)?;
                let suggestions = db::suggestions(&conn, query, 10)?;
                Ok(json!({ "query": query, "suggestions": suggestions }))
            }
            (Method::Post, "/telemetry") => {
                let body = read_body(&mut request, 64 * 1024)?;
                let conn = state.db.lock().map_err(db_error)?;
                let enabled = db::get_setting(&conn, "telemetry.enabled")
                    .map_err(db_error)?
                    .unwrap_or_else(|| "false".into());
                if enabled != "true" {
                    return Ok(json!({ "stored": false, "reason": "disabled" }));
                }
                let event = truncate_utf8(body["event"].as_str().ok_or("event is required")?, 64);
                db::add_telemetry(&conn, event, &body)?;
                Ok(json!({ "stored": true }))
            }
            (Method::Get, "/telemetry") => {
                let conn = state.db.lock().map_err(db_error)?;
                let enabled = db::get_setting(&conn, "telemetry.enabled")
                    .map_err(db_error)?
                    .unwrap_or_else(|| "false".into());
                let count = db::telemetry_count(&conn)?;
                Ok(json!({ "enabled": enabled == "true", "events": count }))
            }
            (Method::Post, "/log") => {
                let body = read_body(&mut request, 64 * 1024)?;
                let level = body["level"].as_str().unwrap_or("INFO");
                let message = truncate_utf8(body["message"].as_str().unwrap_or(""), 4096);
                log(level, message);
                Ok(json!({ "ok": true }))
            }
            (Method::Get, "/adblock/lists") => {
                let adblock = state.adblock.lock().map_err(db_error)?;
                Ok(adblock.status())
            }
            (Method::Post, "/adblock/check") => {
                let body = read_body(&mut request, 64 * 1024)?;
                let url = truncate_utf8(body["url"].as_str().ok_or("url is required")?, 8192);
                let source = truncate_utf8(
                    body["source"].as_str().unwrap_or("https://example.com/"),
                    8192,
                );
                let request_type = truncate_utf8(body["type"].as_str().unwrap_or("script"), 32);
                let request_method = truncate_utf8(body["method"].as_str().unwrap_or("GET"), 16);
                let adblock = state.adblock.lock().map_err(db_error)?;
                adblock.check(url, source, request_type, request_method)
            }
            (Method::Post, "/adblock/rules") => {
                let body = read_body(&mut request, 2 * 1024 * 1024)?;
                let rules = body["rules"].as_str().ok_or("rules is required")?;
                let mut adblock = state.adblock.lock().map_err(db_error)?;
                adblock.append(rules)
            }
            (Method::Post, "/adblock/update") => {
                // SSRF guard: adblock.update_lists() must only use hardcoded https URLs.
                let mut adblock = state.adblock.lock().map_err(db_error)?;
                let result = adblock.update_lists(&state.client);
                if let Ok(value) = &result {
                    log("INFO", &format!("adblock lists updated: {value}"));
                }
                result
            }
            _ => Err(format!("неизвестный маршрут: {method} {path}")),
        }
    })();

    match result {
        Ok(value) => respond_json(request, 200, value),
        Err(error) => {
            log("WARN", &format!("{method} {path}: {error}"));
            let status = if error == TOO_LARGE { 413 } else { 400 };
            respond_json(request, status, json!({ "error": error }));
        }
    }
}

fn main() {
    let mut data_dir: Option<PathBuf> = None;
    let mut port = 0u16;
    let mut parent_pid = 0u32;
    let mut port_file_arg: Option<PathBuf> = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--data-dir" => data_dir = args.next().map(PathBuf::from),
            "--port" => {
                if let Some(value) = args.next() {
                    // 0 asks the OS for an ephemeral loopback port.
                    port = value.parse().unwrap_or(0);
                }
            }
            "--parent-pid" => {
                if let Some(value) = args.next() {
                    parent_pid = value.parse().unwrap_or(0);
                }
            }
            "--port-file" => port_file_arg = args.next().map(PathBuf::from),
            "--token" => {
                eprintln!("amis-backend: --token is not accepted; use AMIS_BACKEND_TOKEN");
                std::process::exit(2);
            }
            _ => {}
        }
    }
    let data_dir = data_dir.unwrap_or_else(default_data_dir);

    for dir in [
        "logs",
        "crashes",
        "store/cache",
        "store/xpi",
        "custom",
        "moderation",
        "adblock",
    ] {
        let path = util::join(&data_dir, &dir.split('/').collect::<Vec<_>>());
        if let Err(error) = ensure_dir(&path) {
            eprintln!("amis-backend: cannot create {}: {error}", path.display());
            std::process::exit(1);
        }
    }

    let log_path = data_dir.join("logs").join("amis-backend.log");
    if let Ok(file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
    {
        let _ = LOGGER.set(Logger {
            file: Mutex::new(file),
        });
    }
    let _ = PANIC_DIR.set(data_dir.join("crashes"));
    std::panic::set_hook(Box::new(|info| {
        let report = format!(
            "Amis backend panic\nwhen: {}\ninfo: {info}\n\nbacktrace:\n{}",
            now_iso(),
            std::backtrace::Backtrace::force_capture()
        );
        log("PANIC", &report);
        if let Some(dir) = PANIC_DIR.get() {
            let path = dir.join(format!("panic-{}.txt", util::unix_secs()));
            let _ = std::fs::write(path, &report);
        }
    }));

    let conn = match db::open(&data_dir.join("amis.db")) {
        Ok(conn) => conn,
        Err(error) => {
            log("FATAL", &error);
            std::process::exit(1);
        }
    };
    let adblock = match Adblock::load(&data_dir) {
        Ok(adblock) => adblock,
        Err(error) => {
            log("FATAL", &format!("adblock: {error}"));
            std::process::exit(1);
        }
    };
    let client = match reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(60))
        .redirect(reqwest::redirect::Policy::limited(10))
        .build()
    {
        Ok(client) => client,
        Err(error) => {
            log("FATAL", &format!("http client: {error}"));
            std::process::exit(1);
        }
    };

    // The token is supplied by the browser through the environment. It is never
    // written to disk and never accepted from the command line. Refuse weak
    // values instead of silently downgrading authentication.
    let token = match std::env::var("AMIS_BACKEND_TOKEN") {
        Ok(value)
            if value.len() >= 32
                && value.chars().all(|ch| ch.is_ascii_hexdigit()) =>
        {
            value
        }
        Ok(_) => {
            log("FATAL", "AMIS_BACKEND_TOKEN must be at least 32 hex characters");
            std::process::exit(2);
        }
        Err(_) => util::random_token(),
    };

    let server = match Server::http(("127.0.0.1", port)) {
        Ok(server) => server,
        Err(error) => {
            log("FATAL", &format!("cannot bind loopback port {port}: {error}"));
            std::process::exit(1);
        }
    };
    let bound_port = server
        .server_addr()
        .to_ip()
        .map(|addr| addr.port())
        .unwrap_or(port);

    let state = Arc::new(State {
        data_dir: data_dir.clone(),
        db: Mutex::new(conn),
        adblock: Mutex::new(adblock),
        client,
        port: bound_port,
        started: Instant::now(),
        token,
        rate: Mutex::new(std::collections::HashMap::new()),
        expensive: Mutex::new(std::collections::HashMap::new()),
    });

    // Per-browser instance file. Contains only public startup data; the bearer
    // token travels exclusively in the child process environment.
    let port_file = port_file_arg.unwrap_or_else(|| data_dir.join("backend.port"));
    if let Some(parent) = port_file.parent() {
        let _ = ensure_dir(parent);
    }
    let tmp_file = port_file.with_extension(format!("tmp-{}", std::process::id()));
    let _ = std::fs::write(
        &tmp_file,
        json!({
            "port": bound_port,
            "pid": std::process::id(),
            "started": now_iso(),
        })
        .to_string(),
    );
    let _ = std::fs::remove_file(&port_file);
    if let Err(error) = std::fs::rename(&tmp_file, &port_file) {
        log("WARN", &format!("cannot write port file: {error}"));
    }
    log(
        "INFO",
        &format!(
            "amis-backend {} listening on http://127.0.0.1:{bound_port} data={} parent={parent_pid}",
            env!("CARGO_PKG_VERSION"),
            data_dir.display()
        ),
    );

    if parent_pid != 0 {
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_secs(2));
            if !process_alive(parent_pid) {
                log("INFO", "parent process exited, shutting down");
                std::process::exit(0);
            }
        });
    }

    for request in server.incoming_requests() {
        let state = state.clone();
        std::thread::spawn(move || handle(request, state));
    }
}
