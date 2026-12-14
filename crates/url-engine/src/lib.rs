//! `url-engine` is the Rust core behind the instant search (`Ctrl+Shift+Enter`).
//!
//! The rule: in "clean URL" mode the browser opens only real URLs - never a
//! search results page and never an intermediate redirect page. Redirect
//! wrappers that are already in the URL are unwrapped to the final target.
//!
//! Plain `Enter` keeps the usual omnibox behaviour: URL if possible,
//! Google search otherwise (Google is the only engine - Ahmia was dropped
//! because there is no Tor).

use std::fmt;

/// Search engines available for plain `Enter`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SearchEngine {
    /// Google - the only engine left after Ahmia was dropped (no Tor).
    #[default]
    Google,
}

impl SearchEngine {
    /// Direct search URL - no intermediate pages.
    pub fn search_url(self, query: &str) -> String {
        match self {
            SearchEngine::Google => {
                format!("https://www.google.com/search?q={}", percent_encode(query))
            }
        }
    }
}

/// How an omnibox input is interpreted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ResolveMode {
    /// Plain `Enter`: URL if possible, search otherwise.
    #[default]
    Normal,
    /// `Ctrl+Shift+Enter`: URL only, never a search, redirects unwrapped.
    CleanUrl,
}

/// Why an input produced no URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolveError {
    /// The input was empty or whitespace.
    Empty,
    /// Clean-URL mode got something that is not a URL.
    NotAUrl(String),
}

impl fmt::Display for ResolveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ResolveError::Empty => write!(f, "empty input"),
            ResolveError::NotAUrl(input) => write!(f, "not a URL: {input}"),
        }
    }
}

impl std::error::Error for ResolveError {}

/// Resolve omnibox input into the URL that should be loaded.
///
/// In [`ResolveMode::CleanUrl`] a non-URL input is an error: nothing is
/// opened and no search happens. In [`ResolveMode::Normal`] non-URL input
/// becomes a direct search URL.
pub fn resolve(
    input: &str,
    mode: ResolveMode,
    engine: SearchEngine,
) -> Result<String, ResolveError> {
    let input = input.trim();
    if input.is_empty() {
        return Err(ResolveError::Empty);
    }
    if let Some(url) = parse_as_url(input) {
        return Ok(unwrap_redirect(&url));
    }
    match mode {
        ResolveMode::CleanUrl => Err(ResolveError::NotAUrl(input.to_string())),
        ResolveMode::Normal => Ok(engine.search_url(input)),
    }
}

/// If `input` can be a URL, return it with a scheme added when missing.
fn parse_as_url(input: &str) -> Option<String> {
    if has_scheme(input) {
        return Some(input.to_string());
    }
    if let Some(rest) = input.strip_prefix("//") {
        return (!rest.is_empty()).then(|| format!("https://{rest}"));
    }
    if input.chars().any(char::is_whitespace) {
        return None;
    }
    let authority = input.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() {
        return None;
    }
    let host = match authority.rsplit_once(':') {
        Some((host, port)) if !port.is_empty() && port.chars().all(|c| c.is_ascii_digit()) => host,
        _ => authority,
    };
    if !is_host_like(host) {
        return None;
    }
    let scheme = if host.eq_ignore_ascii_case("localhost") {
        "http"
    } else {
        "https"
    };
    Some(format!("{scheme}://{input}"))
}

fn has_scheme(input: &str) -> bool {
    if let Some((scheme, rest)) = input.split_once("://") {
        return !rest.is_empty()
            && scheme
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    }
    input.starts_with("about:") || input.starts_with("file:")
}

fn is_host_like(host: &str) -> bool {
    if host.is_empty() || host.len() > 253 {
        return false;
    }
    if host.eq_ignore_ascii_case("localhost") {
        return true;
    }
    if host.parse::<std::net::Ipv4Addr>().is_ok() {
        return true;
    }
    let labels: Vec<&str> = host.split('.').collect();
    if labels.len() < 2 {
        return false;
    }
    let valid_label = |label: &&str| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-')
    };
    if !labels.iter().all(valid_label) {
        return false;
    }
    let tld = labels.last().expect("labels is not empty");
    tld.len() >= 2 && tld.chars().any(|c| c.is_ascii_alphabetic())
}

/// Unwrap well-known redirect wrappers (Google, Facebook, DuckDuckGo, YouTube)
/// so "clean URL" really means the final site and not a redirect page.
pub fn unwrap_redirect(url: &str) -> String {
    let lower = url.to_ascii_lowercase();
    let target_param = if lower.contains("google.") && lower.contains("/url?") {
        Some("q")
    } else if lower.contains("facebook.com") && lower.contains("l.php") {
        Some("u")
    } else if lower.contains("duckduckgo.com") && lower.contains("uddg=") {
        Some("uddg")
    } else if lower.contains("youtube.com") && lower.contains("/redirect") {
        Some("q")
    } else {
        None
    };
    let Some(param) = target_param else {
        return url.to_string();
    };
    let Some((_, query)) = url.split_once('?') else {
        return url.to_string();
    };
    let query = query.split('#').next().unwrap_or(query);
    for pair in query.split('&') {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        if key.eq_ignore_ascii_case(param) {
            let decoded = percent_decode(value);
            if looks_like_web_url(&decoded) {
                return decoded;
            }
        }
    }
    url.to_string()
}

fn looks_like_web_url(candidate: &str) -> bool {
    let lower = candidate.to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

fn percent_encode(input: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(input.len());
    for &byte in input.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            _ => {
                out.push('%');
                out.push(HEX[(byte >> 4) as usize] as char);
                out.push(HEX[(byte & 0x0F) as usize] as char);
            }
        }
    }
    out
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                match (hex_value(bytes[i + 1]), hex_value(bytes[i + 2])) {
                    (Some(hi), Some(lo)) => {
                        out.push((hi << 4) | lo);
                        i += 3;
                    }
                    _ => {
                        out.push(bytes[i]);
                        i += 1;
                    }
                }
            }
            byte => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clean(input: &str) -> Result<String, ResolveError> {
        resolve(input, ResolveMode::CleanUrl, SearchEngine::Google)
    }

    fn normal(input: &str) -> Result<String, ResolveError> {
        resolve(input, ResolveMode::Normal, SearchEngine::Google)
    }

    #[test]
    fn clean_url_accepts_bare_domain() {
        assert_eq!(clean("example.com").unwrap(), "https://example.com");
    }

    #[test]
    fn clean_url_keeps_full_url() {
        assert_eq!(
            clean("https://example.com/a?b=1").unwrap(),
            "https://example.com/a?b=1"
        );
    }

    #[test]
    fn clean_url_never_searches() {
        assert!(clean("котики").is_err());
        assert!(clean("hello world").is_err());
    }

    #[test]
    fn normal_mode_searches_non_urls() {
        let url = normal("котики").unwrap();
        assert!(url.starts_with("https://www.google.com/search?q="));
        assert!(!url.contains(' '));
        assert!(url.contains("%D0%BA")); // 'к' in UTF-8
    }

    #[test]
    fn normal_mode_still_prefers_urls() {
        assert_eq!(normal("example.com").unwrap(), "https://example.com");
    }

    #[test]
    fn localhost_gets_http() {
        assert_eq!(clean("localhost:3000").unwrap(), "http://localhost:3000");
    }

    #[test]
    fn scheme_relative_url() {
        assert_eq!(clean("//example.com/x").unwrap(), "https://example.com/x");
    }

    #[test]
    fn empty_input_is_error() {
        assert_eq!(clean("   "), Err(ResolveError::Empty));
    }

    #[test]
    fn google_redirect_is_unwrapped() {
        let wrapped = "https://www.google.com/url?q=https%3A%2F%2Fexample.com%2Fpage&sa=D";
        assert_eq!(clean(wrapped).unwrap(), "https://example.com/page");
    }

    #[test]
    fn facebook_redirect_is_unwrapped() {
        let wrapped = "https://l.facebook.com/l.php?u=https%3A%2F%2Fexample.org%2F&h=AT0";
        assert_eq!(clean(wrapped).unwrap(), "https://example.org/");
    }

    #[test]
    fn non_redirect_query_is_untouched() {
        let url = "https://example.com/?q=https%3A%2F%2Fother.example";
        assert_eq!(clean(url).unwrap(), url);
    }

    #[test]
    fn numeric_tld_is_not_a_host() {
        assert!(clean("version.1").is_err());
    }
}
