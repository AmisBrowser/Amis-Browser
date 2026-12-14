//! Tiny CLI used to test the clean-URL core without the browser.
//!
//! ```text
//! omnibox example.com            -> https://example.com
//! omnibox --clean "котики"        -> error (clean URL mode never searches)
//! omnibox "котики"               -> https://www.google.com/search?q=...
//! ```

use std::process::ExitCode;

use url_engine::{resolve, ResolveMode, SearchEngine};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let clean = args.iter().any(|arg| arg == "--clean");
    let input = args
        .iter()
        .filter(|arg| arg.as_str() != "--clean")
        .cloned()
        .collect::<Vec<_>>()
        .join(" ");
    let mode = if clean {
        ResolveMode::CleanUrl
    } else {
        ResolveMode::Normal
    };
    match resolve(&input, mode, SearchEngine::Google) {
        Ok(url) => {
            println!("{url}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
