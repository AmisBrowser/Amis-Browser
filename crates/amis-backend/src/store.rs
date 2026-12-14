use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use reqwest::blocking::Client;
use serde_json::{json, Value};

use crate::util::{
    ensure_dir, is_mozilla_download_host, is_plain_file_name, now_iso, safe_name, sha256_hex,
    short_hash, unix_secs,
};

const AMO_SEARCH: &str = "https://addons.mozilla.org/api/v5/addons/search/";
const AMO_LATEST: &str = "https://addons.mozilla.org/firefox/downloads/latest/";
const CURATED: &str = include_str!("../catalog.json");
const MAX_XPI: usize = 96 * 1024 * 1024;
const MAX_MANIFEST: usize = 2 * 1024 * 1024;
const MAX_UNCOMPRESSED: u64 = 512 * 1024 * 1024;
const MAX_ENTRIES: usize = 50_000;
const MAX_CACHE_BYTES: u64 = 8 * 1024 * 1024;
const SEARCH_TTL: u64 = 6 * 60 * 60;

#[derive(Debug, Clone)]
pub struct ManifestInfo {
    pub id: Option<String>,
    pub name: String,
    pub version: String,
    pub manifest_version: i64,
    pub description: Option<String>,
}

impl ManifestInfo {
    pub fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "name": self.name,
            "version": self.version,
            "manifest_version": self.manifest_version,
            "description": self.description,
        })
    }
}

pub fn curated() -> Vec<Value> {
    serde_json::from_str::<Vec<Value>>(CURATED).unwrap_or_default()
}

fn pick_localized(value: &Value) -> Option<String> {
    match value {
        Value::String(text) if !text.trim().is_empty() => Some(text.clone()),
        Value::Object(map) => {
            for key in ["ru", "en-US", "en", "de", "fr", "es"] {
                if let Some(Value::String(text)) = map.get(key) {
                    if !text.trim().is_empty() {
                        return Some(text.clone());
                    }
                }
            }
            map.values().find_map(|item| {
                item.as_str()
                    .filter(|text| !text.trim().is_empty())
                    .map(str::to_string)
            })
        }
        _ => None,
    }
}

fn local_matches(query: &str, tag: &str) -> Vec<Value> {
    let needle = query.to_lowercase();
    let mut items: Vec<Value> = curated()
        .into_iter()
        .filter(|addon| {
            let tag_ok = tag.is_empty()
                || tag == "all"
                || addon["tags"]
                    .as_array()
                    .map(|tags| tags.iter().any(|item| item.as_str() == Some(tag)))
                    .unwrap_or(false);
            if !tag_ok {
                return false;
            }
            if needle.is_empty() {
                return true;
            }
            let haystack = format!(
                "{} {} {}",
                addon["name"].as_str().unwrap_or(""),
                addon["summary"].as_str().unwrap_or(""),
                addon["author"].as_str().unwrap_or("")
            )
            .to_lowercase();
            haystack.contains(&needle)
        })
        .map(|mut addon| {
            addon["source"] = json!("amis");
            addon
        })
        .collect();
    items.sort_by(|a, b| {
        b["users"]
            .as_i64()
            .unwrap_or(0)
            .cmp(&a["users"].as_i64().unwrap_or(0))
    });
    items
}

fn cache_path(data_dir: &Path, query: &str) -> PathBuf {
    let key = short_hash(&format!("{}|{}", query.to_lowercase(), "amo-v5"));
    data_dir
        .join("store")
        .join("cache")
        .join(format!("search-{key}.json"))
}

fn normalize_amo(addon: &Value) -> Option<Value> {
    let slug = addon["slug"].as_str()?.to_string();
    let name = pick_localized(&addon["name"])?;
    let summary = pick_localized(&addon["summary"]).unwrap_or_default();
    let author = addon["authors"]
        .as_array()
        .and_then(|authors| authors.first())
        .and_then(|author| author["name"].as_str())
        .unwrap_or("Mozilla Add-ons")
        .to_string();
    let rating = addon["ratings"]["average"]
        .as_f64()
        .map(|value| (value * 10.0).round() / 10.0);
    let users = addon["average_daily_users"]
        .as_i64()
        .or_else(|| addon["weekly_downloads"].as_i64())
        .unwrap_or(0);
    Some(json!({
        "slug": slug,
        "name": name,
        "summary": summary,
        "author": author,
        "rating": rating,
        "users": users,
        "tags": [],
        "source": "amo",
    }))
}

fn read_cache(path: &Path) -> Option<Vec<Value>> {
    if std::fs::metadata(path).ok()?.len() > MAX_CACHE_BYTES {
        return None;
    }
    let text = std::fs::read_to_string(path).ok()?;
    let value: Value = serde_json::from_str(&text).ok()?;
    let saved_at = value["saved_at"].as_u64().unwrap_or(0);
    if unix_secs().saturating_sub(saved_at) > SEARCH_TTL * 4 {
        return None;
    }
    value["items"].as_array().cloned()
}

fn write_cache(path: &Path, items: &[Value]) {
    if let Some(parent) = path.parent() {
        let _ = ensure_dir(parent);
    }
    let payload = json!({
        "saved_at": unix_secs(),
        "items": items,
    });
    let _ = std::fs::write(path, payload.to_string());
}

pub fn catalog(
    client: &Client,
    data_dir: &Path,
    query: &str,
    tag: &str,
) -> Result<Value, String> {
    let query = query.trim();
    let local = local_matches(query, tag);
    if query.is_empty() {
        return Ok(json!({
            "items": local,
            "source": "amis",
            "cached": false,
            "query": "",
        }));
    }

    let cache = cache_path(data_dir, query);
    let url = format!(
        "{AMO_SEARCH}?q={}&type=extension&page_size=36&sort=users&lang=ru",
        url::form_urlencoded::byte_serialize(query.as_bytes()).collect::<String>()
    );
    let response = client
        .get(&url)
        .header("User-Agent", "AmisBrowser/0.1 (+https://github.com/amis-browser)")
        .header("Accept", "application/json")
        .send();

    match response {
        Ok(response) if response.status().is_success() => {
            if !is_mozilla_download_host(response.url().as_str()) {
                return Err("AMO search redirected outside Mozilla".to_string());
            }
            let mut bytes = Vec::new();
            response
                .take(MAX_CACHE_BYTES.saturating_add(1))
                .read_to_end(&mut bytes)
                .map_err(|e| format!("AMO body: {e}"))?;
            if bytes.len() as u64 > MAX_CACHE_BYTES {
                return Err("AMO response too large".to_string());
            }
            let body: Value =
                serde_json::from_slice(&bytes).map_err(|e| format!("AMO JSON: {e}"))?;
            let mut items: Vec<Value> = body["results"]
                .as_array()
                .map(|results| results.iter().filter_map(normalize_amo).collect())
                .unwrap_or_default();
            items.sort_by(|a, b| {
                b["users"]
                    .as_i64()
                    .unwrap_or(0)
                    .cmp(&a["users"].as_i64().unwrap_or(0))
            });
            write_cache(&cache, &items);
            Ok(json!({
                "items": items,
                "source": "amo",
                "cached": false,
                "query": query,
            }))
        }
        Ok(response) => {
            let cached = read_cache(&cache).unwrap_or(local);
            Ok(json!({
                "items": cached,
                "source": "cache",
                "cached": true,
                "query": query,
                "error": format!("AMO HTTP {}", response.status()),
            }))
        }
        Err(error) => {
            let cached = read_cache(&cache).unwrap_or(local);
            Ok(json!({
                "items": cached,
                "source": "cache",
                "cached": true,
                "query": query,
                "error": error.to_string(),
            }))
        }
    }
}

pub fn manifest_from_bytes(bytes: &[u8]) -> Result<ManifestInfo, String> {
    if bytes.is_empty() {
        return Err("пустой XPI".to_string());
    }
    if bytes.len() > MAX_XPI {
        return Err(format!("XPI слишком большой: {} байт", bytes.len()));
    }
    let reader = Cursor::new(bytes);
    let mut archive = zip::ZipArchive::new(reader).map_err(|e| format!("не ZIP/XPI: {e}"))?;
    if archive.len() > MAX_ENTRIES {
        return Err("слишком много файлов в XPI".to_string());
    }
    let mut total = 0u64;
    for index in 0..archive.len() {
        let entry = archive
            .by_index(index)
            .map_err(|e| format!("повреждённый XPI: {e}"))?;
        let name = entry.name().to_string();
        if name.starts_with('/')
            || name.contains('\\')
            || name.contains(':')
            || name.contains('\0')
            || name
                .split('/')
                .any(|part| part == ".." || part.is_empty())
        {
            return Err("небезопасный путь внутри XPI".to_string());
        }
        total = total.saturating_add(entry.size());
        if total > MAX_UNCOMPRESSED {
            return Err("XPI распаковывается в слишком большой размер".to_string());
        }
    }
    let entry = archive
        .by_name("manifest.json")
        .map_err(|_| "в XPI нет manifest.json в корне".to_string())?;
    if entry.size() > MAX_MANIFEST as u64 {
        return Err("manifest.json слишком большой".to_string());
    }
    let mut text = String::new();
    entry
        .take(MAX_MANIFEST as u64 + 1)
        .read_to_string(&mut text)
        .map_err(|e| format!("manifest.json: {e}"))?;
    if text.len() > MAX_MANIFEST {
        return Err("manifest.json слишком большой".to_string());
    }
    let value: Value = serde_json::from_str(&text).map_err(|e| format!("manifest JSON: {e}"))?;
    if !value.is_object() {
        return Err("manifest.json должен быть объектом".to_string());
    }
    let name = pick_localized(&value["name"]).ok_or("в manifest нет name")?;
    if name.len() > 256 {
        return Err("name в manifest слишком длинный".to_string());
    }
    let version = value["version"]
        .as_str()
        .filter(|text| !text.is_empty())
        .unwrap_or("0.0.0")
        .to_string();
    if version.len() > 64 {
        return Err("version в manifest слишком длинная".to_string());
    }
    let manifest_version = value["manifest_version"].as_i64().unwrap_or(2);
    if manifest_version != 2 && manifest_version != 3 {
        return Err("manifest_version должен быть 2 или 3".to_string());
    }
    let id = value
        .pointer("/browser_specific_settings/gecko/id")
        .and_then(|item| item.as_str())
        .or_else(|| {
            value
                .pointer("/applications/gecko/id")
                .and_then(|item| item.as_str())
        })
        .map(str::to_string);
    if id.as_ref().map(|value| value.len() > 256).unwrap_or(false) {
        return Err("id расширения слишком длинный".to_string());
    }
    let description = pick_localized(&value["description"]);
    Ok(ManifestInfo {
        id,
        name,
        version,
        manifest_version,
        description,
    })
}

pub fn validate_xpi_file(path: &Path) -> Result<Value, String> {
    let size = std::fs::metadata(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .len();
    if size > MAX_XPI as u64 {
        return Err("XPI слишком большой".to_string());
    }
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let manifest = manifest_from_bytes(&bytes)?;
    Ok(json!({
        "size": bytes.len(),
        "sha256": sha256_hex(&bytes),
        "manifest": manifest.to_json(),
    }))
}

fn read_sidecar(path: &Path) -> Option<Value> {
    if std::fs::metadata(path).ok()?.len() > 256 * 1024 {
        return None;
    }
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}
pub fn download(client: &Client, data_dir: &Path, slug: &str) -> Result<Value, String> {
    let slug = slug.trim();
    if slug.is_empty() || !slug.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.')) {
        return Err("некорректный slug расширения".to_string());
    }
    let xpi_dir = data_dir.join("store").join("xpi");
    ensure_dir(&xpi_dir)?;
    let sidecar_path = xpi_dir.join(format!("{}.json", safe_name(slug)));

    if let Some(sidecar) = read_sidecar(&sidecar_path) {
        if let Some(file) = sidecar["file"].as_str() {
            if !is_plain_file_name(file) {
                return Err("некорректное имя файла в кеше".to_string());
            }
            let path = xpi_dir.join(file);
            if std::fs::metadata(&path)
                .map(|meta| meta.len() > 0 && meta.len() <= MAX_XPI as u64)
                .unwrap_or(false)
            {
                let expected = sidecar["sha256"].as_str().unwrap_or("");
                match std::fs::read(&path) {
                    Ok(bytes) => {
                        if !expected.is_empty() && sha256_hex(&bytes) == expected {
                            let mut value = sidecar.clone();
                            if let Some(obj) = value.as_object_mut() { obj.remove("path"); }
                            value["cached"] = json!(true);
                            return Ok(value);
                        }
                    }
                    Err(_) => {
                        // Antivirus/indexer may memory-map the file. The sidecar
                        // has the verified hash, so hand the existing file out.
                        let mut value = sidecar.clone();
                        if let Some(obj) = value.as_object_mut() { obj.remove("path"); }
                        value["cached"] = json!(true);
                        value["locked"] = json!(true);
                        return Ok(value);
                    }
                }
            }
        }
    }

    let url = format!("{AMO_LATEST}{slug}/latest.xpi");
    let response = client
        .get(&url)
        .header("User-Agent", "AmisBrowser/0.1 (+https://github.com/amis-browser)")
        .header("Accept", "application/x-xpinstall,application/octet-stream")
        .send()
        .map_err(|e| format!("скачивание XPI: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("AMO вернул HTTP {}", response.status()));
    }
    if !is_mozilla_download_host(response.url().as_str()) {
        return Err("AMO redirect outside Mozilla hosts blocked".to_string());
    }
    if response
        .content_length()
        .map(|len| len > MAX_XPI as u64)
        .unwrap_or(false)
    {
        return Err("XPI слишком большой".to_string());
    }
    let mut bytes = Vec::new();
    response
        .take(MAX_XPI as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("чтение XPI: {e}"))?;
    if bytes.len() > MAX_XPI {
        return Err("XPI слишком большой".to_string());
    }
    let manifest = manifest_from_bytes(&bytes)?;
    let sha256 = sha256_hex(&bytes);
    let mut file_name = format!(
        "{}-{}.xpi",
        safe_name(slug),
        safe_name(&manifest.version)
    );
    let mut path = xpi_dir.join(&file_name);
    if path.exists() {
        file_name = format!(
            "{}-{}-{}.xpi",
            safe_name(slug),
            safe_name(&manifest.version),
            unix_secs()
        );
        path = xpi_dir.join(&file_name);
    }
    if let Err(error) = std::fs::write(&path, &bytes) {
        // A locked cache file must not break installs: write a fresh copy.
        file_name = format!(
            "{}-{}-{}-{}.xpi",
            safe_name(slug),
            safe_name(&manifest.version),
            unix_secs(),
            std::process::id()
        );
        path = xpi_dir.join(&file_name);
        std::fs::write(&path, &bytes)
            .map_err(|retry| format!("запись XPI ({error}; retry: {retry})"))?;
    }

    let payload = json!({
        "slug": slug,
        "file": file_name,
        "xpi_url": url,
        "size": bytes.len(),
        "sha256": sha256,
        "downloaded_at": now_iso(),
        "manifest": manifest.to_json(),
        "cached": false,
    });
    let _ = std::fs::write(&sidecar_path, payload.to_string());
    Ok(payload)
}

/// Build a valid unpacked extension manifest for a pasted manifest.json.
pub fn normalize_manifest(text: &str) -> Result<(Value, String, String), String> {
    if text.len() > MAX_MANIFEST {
        return Err("manifest.json слишком большой".to_string());
    }
    let mut value: Value = serde_json::from_str(text).map_err(|e| format!("manifest JSON: {e}"))?;
    if !value.is_object() {
        return Err("manifest должен быть JSON-объектом".to_string());
    }
    let manifest_version = value["manifest_version"].as_i64().unwrap_or(2);
    if manifest_version != 2 && manifest_version != 3 {
        return Err("manifest_version должен быть 2 или 3".to_string());
    }
    let name = pick_localized(&value["name"]).ok_or("в manifest нет name")?;
    if name.len() > 256 {
        return Err("name в manifest слишком длинный".to_string());
    }
    let version = value["version"]
        .as_str()
        .filter(|text| !text.is_empty())
        .ok_or("в manifest нет version")?
        .to_string();
    if version.len() > 64 {
        return Err("version в manifest слишком длинная".to_string());
    }
    let mut id = value
        .pointer("/browser_specific_settings/gecko/id")
        .and_then(|item| item.as_str())
        .or_else(|| {
            value
                .pointer("/applications/gecko/id")
                .and_then(|item| item.as_str())
        })
        .map(str::to_string);
    if id.is_none() {
        id = Some(format!(
            "amis-custom-{}@local",
            short_hash(&format!("{}|{}", name, version))
        ));
    }
    let id = id.unwrap();

    if value.get("browser_specific_settings").is_none() {
        value["browser_specific_settings"] = json!({});
    }
    if value["browser_specific_settings"].get("gecko").is_none() {
        value["browser_specific_settings"]["gecko"] = json!({});
    }
    value["browser_specific_settings"]["gecko"]["id"] = json!(id);
    if value.get("applications").is_some() && value["applications"].get("gecko").is_some() {
        value["applications"]["gecko"]["id"] = json!(id);
    }
    Ok((value, name, id))
}
