use std::io::Read;
use std::path::{Path, PathBuf};

use reqwest::blocking::Client;
use serde_json::{json, Value};

use crate::util::ensure_dir;

const MAX_RULES_BYTES: usize = 16 * 1024 * 1024;

fn easylist_host(url: &str) -> bool {
    url::Url::parse(url)
        .ok()
        .and_then(|url| url.host_str().map(str::to_ascii_lowercase))
        .map(|host| host == "easylist.to" || host.ends_with(".easylist.to"))
        .unwrap_or(false)
}

const DEFAULT_RULES: &str = "\
! Amis built-in minimal filter list
||doubleclick.net^
||googlesyndication.com^
||googleadservices.com^
||adservice.google.com^
||adnxs.com^
||scorecardresearch.com^
||criteo.com^
||taboola.com^
||outbrain.com^
||ads.yahoo.com^
||amazon-adsystem.com^
||facebook.net^$third-party
";

pub struct Adblock {
    pub path: PathBuf,
    pub rules: String,
    pub engine: adblock::Engine,
}

impl Adblock {
    pub fn load(data_dir: &Path) -> Result<Self, String> {
        let dir = data_dir.join("adblock");
        ensure_dir(&dir)?;
        let path = dir.join("rules.txt");
        let rules = match std::fs::metadata(&path) {
            Ok(meta) if meta.len() > MAX_RULES_BYTES as u64 => {
                std::fs::write(&path, DEFAULT_RULES).map_err(|e| e.to_string())?;
                DEFAULT_RULES.to_string()
            }
            _ => match std::fs::read_to_string(&path) {
                Ok(text) if text.lines().any(|line| !line.trim().is_empty()) => text,
                _ => {
                    std::fs::write(&path, DEFAULT_RULES).map_err(|e| e.to_string())?;
                    DEFAULT_RULES.to_string()
                }
            },
        };
        let engine = adblock::Engine::new_with_list_text(rules.clone());
        Ok(Self {
            path,
            rules,
            engine,
        })
    }

    pub fn rule_count(&self) -> usize {
        self.rules
            .lines()
            .filter(|line| {
                let line = line.trim();
                !line.is_empty() && !line.starts_with('!') && !line.starts_with('[')
            })
            .count()
    }

    pub fn status(&self) -> Value {
        json!({
            "enabled": true,
            "engine": "adblock-rust 0.13",
            "rules": self.rule_count(),
            "bytes": self.rules.len(),
            "easylist": self.rules.contains("! === easylist ==="),
            "easyprivacy": self.rules.contains("! === easyprivacy ==="),
        })
    }

    pub fn rebuild(&mut self, rules: String) -> Result<(), String> {
        if rules.len() > MAX_RULES_BYTES {
            return Err("набор правил слишком большой".to_string());
        }
        self.engine = adblock::Engine::new_with_list_text(rules.clone());
        self.rules = rules;
        std::fs::write(&self.path, &self.rules).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn append(&mut self, extra: &str) -> Result<Value, String> {
        if extra.len() > 2 * 1024 * 1024 {
            return Err("слишком много правил за один раз".to_string());
        }
        let mut rules = self.rules.clone();
        if rules.len().saturating_add(extra.len()).saturating_add(2) > MAX_RULES_BYTES {
            return Err("набор правил слишком большой".to_string());
        }
        if !rules.ends_with('\n') {
            rules.push('\n');
        }
        rules.push_str(extra);
        if !rules.ends_with('\n') {
            rules.push('\n');
        }
        self.rebuild(rules)?;
        Ok(json!({
            "rules": self.rule_count(),
            "added_bytes": extra.len(),
        }))
    }

    pub fn check(
        &self,
        url: &str,
        source: &str,
        request_type: &str,
        method: &str,
    ) -> Result<Value, String> {
        let request = adblock::request::Request::new(url, source, request_type, method)
            .map_err(|e| format!("request: {e:?}"))?;
        let result = self.engine.check_network_request(&request);
        Ok(json!({
            "url": url,
            "source": source,
            "type": request_type,
            "matched": result.filter.is_some(),
            "blocked": result.should_block(),
            "important": result.important,
            "exception": result.exception.is_some(),
            "redirect": result.redirect,
            "rewritten_url": result.rewritten_url,
        }))
    }

    pub fn update_lists(&mut self, client: &Client) -> Result<Value, String> {
        let sources = [
            ("easylist", "https://easylist.to/easylist/easylist.txt"),
            ("easyprivacy", "https://easylist.to/easylist/easyprivacy.txt"),
        ];
        let mut combined = String::from("! Amis adblock lists (EasyList + EasyPrivacy)\n");
        let mut stats = Vec::new();
        for (name, url) in sources {
            let response = client
                .get(url)
                .header("User-Agent", "AmisBrowser/0.1 adblock-rust")
                .timeout(std::time::Duration::from_secs(45))
                .send()
                .map_err(|e| format!("{name}: {e}"))?;
            if !response.status().is_success() {
                return Err(format!("{name}: HTTP {}", response.status()));
            }
            if !easylist_host(response.url().as_str()) {
                return Err(format!("{name}: redirect outside easylist.to"));
            }
            let mut bytes = Vec::new();
            response
                .take(MAX_RULES_BYTES as u64 / 2)
                .read_to_end(&mut bytes)
                .map_err(|e| format!("{name}: {e}"))?;
            if bytes.len() >= MAX_RULES_BYTES / 2 {
                return Err(format!("{name}: список слишком большой"));
            }
            let text = String::from_utf8_lossy(&bytes).into_owned();
            stats.push(json!({ "name": name, "bytes": text.len() }));
            combined.push_str(&format!("\n! === {name} ===\n"));
            combined.push_str(&text);
            combined.push('\n');
        }
        self.rebuild(combined)?;
        Ok(json!({
            "ok": true,
            "rules": self.rule_count(),
            "bytes": self.rules.len(),
            "sources": stats,
        }))
    }
}
