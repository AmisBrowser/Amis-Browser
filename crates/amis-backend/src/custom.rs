use std::fs::File;
use std::io::Write;
use std::path::Path;

use base64::Engine as _;
use reqwest::blocking::Client;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::store::{manifest_from_bytes, normalize_manifest};
use crate::util::{
    ensure_dir, is_public_https_url, now_iso, safe_name, sha256_hex, short_hash, truncate_utf8,
    unix_secs,
};

fn custom_dir_name(id: &str) -> String {
    format!("ext-{}-{}", safe_name(id), &short_hash(id)[..12])
}

fn write_xpi(path: &Path, manifest_text: &str) -> Result<(), String> {
    let file = File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    zip.start_file("manifest.json", options)
        .map_err(|e| format!("zip manifest: {e}"))?;
    zip.write_all(manifest_text.as_bytes())
        .map_err(|e| format!("zip write: {e}"))?;
    let mut file = zip.finish().map_err(|e| format!("zip finish: {e}"))?;
    file.flush().map_err(|e| format!("zip flush: {e}"))?;
    file.sync_all().map_err(|e| format!("zip sync: {e}"))?;
    drop(file);
    Ok(())
}

pub fn save_manifest(data_dir: &Path, manifest_text: &str) -> Result<Value, String> {
    if manifest_text.len() > 2 * 1024 * 1024 {
        return Err("manifest.json is too large".to_string());
    }
    let (manifest, name, id) = normalize_manifest(manifest_text)?;
    let dir_name = custom_dir_name(&id);
    let xpi_file = format!("{dir_name}.xpi");
    let custom_root = data_dir.join("custom");
    let ext_dir = custom_root.join(&dir_name);
    ensure_dir(&ext_dir)?;
    let pretty = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;
    std::fs::write(ext_dir.join("manifest.json"), &pretty)
        .map_err(|e| format!("manifest.json: {e}"))?;
    let xpi_path = custom_root.join(&xpi_file);
    write_xpi(&xpi_path, &pretty)?;

    // Windows can briefly expose the freshly written file before the handle is
    // fully released (antivirus / indexer). Retry instead of failing the install.
    let mut bytes = Vec::new();
    for _ in 0..10 {
        bytes = std::fs::read(&xpi_path).map_err(|e| e.to_string())?;
        if !bytes.is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
    let info = manifest_from_bytes(&bytes)?;
    Ok(json!({
        "id": id,
        "name": name,
        "dir_name": dir_name,
        "xpi_file": format!("{dir_name}.xpi"),
        "size": bytes.len(),
        "sha256": sha256_hex(&bytes),
        "manifest": info.to_json(),
        "created_at": now_iso(),
    }))
}

pub fn list_custom(data_dir: &Path) -> Result<Value, String> {
    let root = data_dir.join("custom");
    let mut items = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let manifest_path = path.join("manifest.json");
            let Ok(text) = std::fs::read_to_string(&manifest_path) else {
                continue;
            };
            let Ok(manifest) = serde_json::from_str::<Value>(&text) else {
                continue;
            };
            let id = manifest
                .pointer("/browser_specific_settings/gecko/id")
                .and_then(|item| item.as_str())
                .or_else(|| {
                    manifest
                        .pointer("/applications/gecko/id")
                        .and_then(|item| item.as_str())
                })
                .unwrap_or("")
                .to_string();
            let dir_name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            let xpi_name = format!("{dir_name}.xpi");
            let xpi = root.join(&xpi_name);
            let updated_at = std::fs::metadata(&manifest_path)
                .ok()
                .and_then(|meta| meta.modified().ok())
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|duration| duration.as_secs())
                .unwrap_or(0);
            items.push(json!({
                "id": id,
                "name": manifest["name"],
                "version": manifest["version"],
                "dir_name": dir_name,
                "xpi_file": xpi_name,
                "xpi_exists": xpi.exists(),
                "updated_at": updated_at,
            }));
        }
    }
    items.sort_by(|a, b| {
        b["updated_at"]
            .as_u64()
            .unwrap_or(0)
            .cmp(&a["updated_at"].as_u64().unwrap_or(0))
    });
    Ok(Value::Array(items))
}

fn strip_data_url(text: &str) -> &str {
    match text.find("base64,") {
        Some(index) => &text[index + 7..],
        None => text,
    }
}

#[derive(Debug, Deserialize)]
pub struct SubmitPayload {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub filename: String,
    #[serde(alias = "data", alias = "file")]
    pub data_base64: String,
}

pub fn submit(
    data_dir: &Path,
    _client: &Client,
    endpoint: &str,
    payload: &SubmitPayload,
) -> Result<Value, String> {
    let name = truncate_utf8(payload.name.trim(), 128);
    if name.is_empty() {
        return Err("extension name is required".to_string());
    }
    let description = truncate_utf8(payload.description.trim(), 4096);
    if description.len() < 10 {
        return Err("description must be at least 10 characters".to_string());
    }
    let endpoint = endpoint.trim();
    if !endpoint.is_empty() && !is_public_https_url(endpoint) {
        return Err("moderation.endpoint must be a public HTTPS URL".to_string());
    }
    let raw = strip_data_url(payload.data_base64.trim());
    if raw.len() > 128 * 1024 * 1024 {
        return Err("file is larger than 96 MB".to_string());
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(raw)
        .map_err(|e| format!("base64: {e}"))?;
    if bytes.len() > 96 * 1024 * 1024 {
        return Err("file is larger than 96 MB".to_string());
    }
    let info = manifest_from_bytes(&bytes)?;
    let sha256 = sha256_hex(&bytes);
    let id = format!(
        "{}-{}-{}",
        unix_secs(),
        &sha256[..8],
        &crate::util::random_token()[..8]
    );
    let queue_root = data_dir.join("moderation");
    let dir = queue_root.join(&id);
    ensure_dir(&dir)?;
    std::fs::write(dir.join("extension.xpi"), &bytes)
        .map_err(|e| format!("writing XPI: {e}"))?;

    let filename = if payload.filename.trim().is_empty() {
        format!("{}.xpi", safe_name(&info.name))
    } else {
        let stem = payload
            .filename
            .trim()
            .strip_suffix(".xpi")
            .or_else(|| payload.filename.trim().strip_suffix(".XPI"))
            .unwrap_or(payload.filename.trim());
        format!("{}.xpi", safe_name(stem))
    };
    let mut metadata = json!({
        "id": id,
        "name": name,
        "description": description,
        "filename": filename,
        "sha256": sha256,
        "size": bytes.len(),
        "manifest": info.to_json(),
        "status": "pending",
        "created_at": now_iso(),
    });

    let mut remote = Value::Null;
    if !endpoint.is_empty() {
        let body = json!({
            "id": id,
            "name": name,
            "description": description,
            "filename": filename,
            "manifest": info.to_json(),
            "data_base64": base64::engine::general_purpose::STANDARD.encode(&bytes),
        });
        // Never follow redirects: a user-controlled endpoint must not be able
        // to bounce the submission into a private network address.
        let remote_client = reqwest::blocking::Client::builder()
            .timeout(std::time::Duration::from_secs(20))
            .redirect(reqwest::redirect::Policy::none())
            .build();
        match remote_client {
            Ok(remote_client) => match remote_client.post(endpoint).json(&body).send() {
                Ok(response) => {
                    remote = json!({ "status": response.status().as_u16(), "ok": response.status().is_success() });
                }
                Err(error) => {
                    remote = json!({ "error": error.to_string() });
                }
            },
            Err(error) => {
                remote = json!({ "error": error.to_string() });
            }
        }
        metadata["remote"] = remote.clone();
    }

    std::fs::write(
        dir.join("submission.json"),
        serde_json::to_string_pretty(&metadata).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("submission.json: {e}"))?;

    Ok(json!({
        "id": id,
        "status": "pending",
        "queue": id,
        "remote": remote,
        "manifest": info.to_json(),
    }))
}

pub fn list_queue(data_dir: &Path) -> Result<Value, String> {
    let root = data_dir.join("moderation");
    let mut items = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let metadata_path = path.join("submission.json");
            if std::fs::metadata(&metadata_path).map(|m| m.len() > 64 * 1024).unwrap_or(true) {
                continue;
            }
            if let Ok(text) = std::fs::read_to_string(&metadata_path) {
                if let Ok(mut value) = serde_json::from_str::<Value>(&text) {
                    value["dir_name"] = json!(
                        path.file_name()
                            .map(|name| name.to_string_lossy().into_owned())
                            .unwrap_or_default()
                    );
                    items.push(value);
                }
            }
        }
    }
    items.sort_by(|a, b| {
        b["created_at"]
            .as_str()
            .unwrap_or("")
            .cmp(a["created_at"].as_str().unwrap_or(""))
    });
    Ok(Value::Array(items))
}

pub fn set_status(data_dir: &Path, id: &str, status: &str) -> Result<Value, String> {
    if !matches!(status, "pending" | "approved" | "rejected") {
        return Err("status must be pending, approved, or rejected".to_string());
    }
    let parts: Vec<&str> = id.split('-').collect();
    let valid_id = parts.len() == 3
        && parts[0].len() >= 10
        && parts[0].chars().all(|ch| ch.is_ascii_digit())
        && parts[1].len() == 8
        && parts[1].chars().all(|ch| ch.is_ascii_hexdigit())
        && parts[2].len() == 8
        && parts[2].chars().all(|ch| ch.is_ascii_hexdigit());
    if !valid_id {
        return Err("invalid submission id".to_string());
    }
    let dir = data_dir.join("moderation").join(id);
    let path = dir.join("submission.json");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("submission not found: {e}"))?;
    let mut value: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    value["status"] = json!(status);
    value["reviewed_at"] = json!(now_iso());
    std::fs::write(
        &path,
        serde_json::to_string_pretty(&value).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok(value)
}


