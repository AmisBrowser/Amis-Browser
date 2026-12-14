//! Amis Browser portable single-file launcher.
//!
//! The packaging script appends a ZIP payload and a small footer to this
//! executable. On first run we extract the payload to a versioned folder under
//! `%LOCALAPPDATA%\AmisBrowser`, then start the real `amis.exe` from there.
//! Subsequent runs reuse the already extracted copy.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::env;
use std::fs::{self, File};
use std::io::{self, BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use zip::ZipArchive;

const MAGIC: &[u8; 8] = b"AMISPKG1";
const FOOTER_LEN: u64 = 32;
const COPY_BUFFER: usize = 1024 * 1024;

#[derive(Debug)]
struct Footer {
    offset: u64,
    length: u64,
    build_id: u64,
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            report_error(&error);
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let self_path = env::current_exe().map_err(|e| format!("cannot locate launcher: {e}"))?;
    let footer = read_footer(&self_path)?;
    let cache_root = cache_root()?;
    let target = cache_root.join(format!("app-{}", footer.build_id));
    let marker = target.join(".amis-ready");
    let browser = target.join("amis.exe");

    if !marker.exists() || !browser.exists() {
        extract(&self_path, &footer, &target, &marker)?;
    }

    let mut forwarded: Vec<std::ffi::OsString> = env::args_os().skip(1).collect();
    let extract_only = forwarded
        .first()
        .map(|arg| arg == "--amis-extract-only")
        .unwrap_or(false);
    if extract_only {
        forwarded.remove(0);
    }

    if !browser.exists() {
        return Err(format!(
            "the extracted browser is incomplete: {} is missing",
            browser.display()
        ));
    }

    if extract_only {
        return Ok(());
    }

    let mut command = Command::new(&browser);
    command.current_dir(&target);
    command.args(forwarded);

    // amis.exe may be linked as a console subsystem binary in older builds.
    // Start it without a console window so only the browser window appears.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        command.creation_flags(CREATE_NO_WINDOW);
    }

    command
        .spawn()
        .map_err(|e| format!("cannot start {}: {e}", browser.display()))?;
    Ok(())
}

fn read_footer(path: &Path) -> Result<Footer, String> {
    let mut file = File::open(path).map_err(|e| format!("cannot open launcher: {e}"))?;
    let file_len = file
        .metadata()
        .map_err(|e| format!("cannot inspect launcher: {e}"))?
        .len();

    if file_len < FOOTER_LEN {
        return Err("this file does not contain an Amis Browser payload".into());
    }

    file.seek(SeekFrom::End(-(FOOTER_LEN as i64)))
        .map_err(|e| format!("cannot read launcher footer: {e}"))?;

    let mut footer = [0u8; 32];
    file.read_exact(&mut footer)
        .map_err(|e| format!("cannot read launcher footer: {e}"))?;

    if &footer[0..8] != MAGIC {
        return Err("this file is not an Amis Browser portable build".into());
    }

    let offset = u64::from_le_bytes(footer[8..16].try_into().unwrap());
    let length = u64::from_le_bytes(footer[16..24].try_into().unwrap());
    let build_id = u64::from_le_bytes(footer[24..32].try_into().unwrap());

    if offset
        .checked_add(length)
        .map_or(true, |end| end > file_len - FOOTER_LEN)
    {
        return Err("the embedded browser payload is corrupt (bad sizes)".into());
    }

    Ok(Footer {
        offset,
        length,
        build_id,
    })
}

/// Presents only the ZIP slice of the self-extracting executable to the zip
/// reader, with positions relative to the beginning of the payload.
struct PayloadReader {
    file: File,
    start: u64,
    len: u64,
    pos: u64,
    file_pos: u64,
}

impl PayloadReader {
    fn new(mut file: File, start: u64, len: u64) -> io::Result<Self> {
        file.seek(SeekFrom::Start(start))?;
        Ok(Self {
            file,
            start,
            len,
            pos: 0,
            file_pos: 0,
        })
    }
}

impl Read for PayloadReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.pos >= self.len || buf.is_empty() {
            return Ok(0);
        }
        let available = (self.len - self.pos).min(buf.len() as u64) as usize;
        let wanted = self.start + self.pos;
        if self.file_pos != wanted {
            self.file.seek(SeekFrom::Start(wanted))?;
            self.file_pos = wanted;
        }
        let read = self.file.read(&mut buf[..available])?;
        self.pos += read as u64;
        self.file_pos += read as u64;
        Ok(read)
    }
}

impl Seek for PayloadReader {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        let requested = match pos {
            SeekFrom::Start(offset) => Some(offset as i128),
            SeekFrom::Current(delta) => Some(self.pos as i128 + delta as i128),
            SeekFrom::End(delta) => Some(self.len as i128 + delta as i128),
        };
        let requested = requested.filter(|value| *value >= 0 && *value <= self.len as i128);
        let new_pos = requested.ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "seek outside browser payload")
        })?;
        self.pos = new_pos as u64;
        Ok(self.pos)
    }
}

fn cache_root() -> Result<PathBuf, String> {
    if let Some(local) = env::var_os("LOCALAPPDATA") {
        return Ok(PathBuf::from(local).join("AmisBrowser"));
    }
    if let Some(profile) = env::var_os("USERPROFILE") {
        return Ok(PathBuf::from(profile)
            .join("AppData")
            .join("Local")
            .join("AmisBrowser"));
    }
    Ok(env::temp_dir().join("AmisBrowser"))
}

fn extract(
    self_path: &Path,
    footer: &Footer,
    target: &Path,
    marker: &Path,
) -> Result<(), String> {
    let parent = target
        .parent()
        .ok_or_else(|| "invalid extraction path".to_string())?;
    fs::create_dir_all(parent)
        .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;

    let temp = parent.join(format!(
        "app-{}.tmp-{}",
        footer.build_id,
        std::process::id()
    ));
    if temp.exists() {
        fs::remove_dir_all(&temp)
            .map_err(|e| format!("cannot clear old temporary folder: {e}"))?;
    }
    fs::create_dir_all(&temp)
        .map_err(|e| format!("cannot create temporary folder: {e}"))?;

    {
        let file = File::open(self_path)
            .map_err(|e| format!("cannot reopen launcher: {e}"))?;
        let payload = PayloadReader::new(file, footer.offset, footer.length)
            .map_err(|e| format!("cannot seek to browser payload: {e}"))?;

        let mut archive = ZipArchive::new(BufReader::with_capacity(COPY_BUFFER, payload))
            .map_err(|e| format!("cannot open embedded browser archive: {e}"))?;

        for index in 0..archive.len() {
            let mut entry = archive
                .by_index(index)
                .map_err(|e| format!("cannot read archive entry {index}: {e}"))?;
            let Some(name) = entry.enclosed_name().map(|name| name.to_owned()) else {
                continue;
            };
            if name.as_os_str().is_empty() {
                continue;
            }

            let output = temp.join(&name);
            if entry.is_dir() {
                fs::create_dir_all(&output)
                    .map_err(|e| format!("cannot create {}: {e}", output.display()))?;
                continue;
            }
            if let Some(directory) = output.parent() {
                fs::create_dir_all(directory)
                    .map_err(|e| format!("cannot create {}: {e}", directory.display()))?;
            }
            let mut writer = File::create(&output)
                .map_err(|e| format!("cannot create {}: {e}", output.display()))?;
            io::copy(&mut entry, &mut writer)
                .map_err(|e| format!("cannot extract {}: {e}", output.display()))?;
            writer
                .flush()
                .map_err(|e| format!("cannot write {}: {e}", output.display()))?;
        }
    }

    fs::write(temp.join(".amis-ready"), footer.build_id.to_string())
        .map_err(|e| format!("cannot finish extraction: {e}"))?;

    // A crashed previous run may have left a folder without a marker. It is
    // safe to replace; the marker is written only after a complete extraction.
    if target.exists() {
        fs::remove_dir_all(target)
            .map_err(|e| format!("cannot replace old browser files: {e}"))?;
    }
    fs::rename(&temp, target)
        .map_err(|e| format!("cannot move extracted browser into place: {e}"))?;

    if !marker.exists() {
        return Err("extraction finished but the readiness marker is missing".into());
    }
    Ok(())
}

fn report_error(error: &str) {
    let log_path = cache_root()
        .map(|root| root.join("launcher.log"))
        .unwrap_or_else(|_| env::temp_dir().join("amis-launcher.log"));
    if let Some(parent) = log_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(mut log) = File::create(&log_path) {
        let _ = writeln!(log, "Amis Browser portable launcher error:\n{error}");
    }

    let message = format!(
        "Не удалось запустить Amis Browser.\n\n{error}\n\nПодробности: {}",
        log_path.display()
    );
    show_message(&message);
}

#[cfg(windows)]
fn show_message(message: &str) {
    use std::os::windows::ffi::OsStrExt;
    use std::ffi::OsStr;
    use winapi::um::winuser::{MessageBoxW, MB_ICONERROR, MB_OK};

    let wide: Vec<u16> = OsStr::new(message)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let title: Vec<u16> = "Amis Browser"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            wide.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

#[cfg(not(windows))]
fn show_message(message: &str) {
    eprintln!("{message}");
}
