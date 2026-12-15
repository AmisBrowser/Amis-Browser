# Amis Browser

> Canonical repository: <https://github.com/AmisBrowser/Amis-Browser>

Amis Browser is an experimental browser built on Gecko/Firefox with a custom
shell and a local Rust backend for extension catalog, XPI validation/install,
SQLite settings, history, bookmarks, and adblock.

> **Status: Alpha / DEV PREVIEW**
>
> This is not a security-hardened browser and not a Firefox replacement. The
> preview build runs Gecko in single-process mode, so web pages share the shell
> process and are **not sandboxed**. Do not use it for sensitive accounts,
> banking, or other high-value browsing. See [SECURITY.md](SECURITY.md).

## What works

- Exactly one browser window on launch. `AmisContentHandler` is the only window
  creator; `toolkit.defaultChromeURI` is deliberately not set.
- Tabs, address bar, back/forward/reload, search, DEV PREVIEW badge.
- F11 fullscreen, Ctrl+L address bar, Ctrl+R reload, Ctrl+Shift+Enter strict URL.
- Extension store: AMO catalog, XPI download through the Rust backend, manifest
  and ZIP validation, signed extension installs.
- Custom unsigned extensions are blocked by default
  (`xpinstall.signatures.required=true`). Temporary install is possible only
  after an explicit confirmation and lasts until restart.
- Local backend on `127.0.0.1`, ephemeral per-launch port, bearer token kept in
  memory and the child process environment (never written to disk).
- No telemetry, studies, sponsored content, or custom updater.

## Build

```powershell
cargo build --release -p amis-backend
cargo build --release -p amis-portable
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\sync-app.ps1
cd F:\gecko\firefox
cmd /c "mach.cmd build"
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\make-portable.ps1
```

Full prerequisites: [docs/BUILD.md](docs/BUILD.md).
Release checklist: [docs/RELEASE.md](docs/RELEASE.md).

## Run

```powershell
F:\gecko\AmisBrowser.exe
```

The portable launcher extracts the payload to
`%LOCALAPPDATA%\AmisBrowser\app-<build-id>` and starts `amis.exe` without a
console window.

## Security summary

- Loopback-only backend with exact Host/Origin checks and a CSPRNG bearer token.
- One backend instance per browser launch, ephemeral port; the instance file
  contains only port, PID, and start time.
- XPI downloads are size-capped and validated; ZIP paths, entry counts, and
  unpacked sizes are checked; manifest reads are bounded.
- Unsigned permanent installs are disabled by default; temporary installs need
  explicit confirmation.
- **Preview limitation:** e10s and sandboxing are disabled because the minimal
  launcher does not ship the Windows sandbox broker. See [SECURITY.md](SECURITY.md).

## License

Project code is MPL-2.0; see [LICENSE](LICENSE). Gecko/Firefox and Rust
dependency notices are in [NOTICE.txt](NOTICE.txt),
[THIRD_PARTY_NOTICES.txt](THIRD_PARTY_NOTICES.txt), and
[docs/THIRD_PARTY_LICENSES.md](docs/THIRD_PARTY_LICENSES.md).
Gecko revision and the local patch manifest are in
[GECKO_REVISION.txt](GECKO_REVISION.txt) and
[docs/GECKO_PATCHES.md](docs/GECKO_PATCHES.md).
Privacy: [docs/PRIVACY.md](docs/PRIVACY.md).
Code signing is not enabled yet; releases are unsigned previews. See
[docs/CODE_SIGNING.md](docs/CODE_SIGNING.md).
