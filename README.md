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
> banking, or other high-value browsing. Details and limitations:
> [SECURITY.md](SECURITY.md).

## What works

- Exactly one browser window on launch. `AmisContentHandler` is the only window
  creator; `toolkit.defaultChromeURI` is deliberately not set.
- Tabs, address bar, back/forward/reload, search, DEV PREVIEW badge.
- F11 fullscreen, Ctrl+L address bar, Ctrl+R reload, Ctrl+Shift+Enter strict URL.
- English-only user interface. There are no locale packs and no Russian UI
  strings in the browser shell or backend.
- Extension store: AMO catalog, XPI download through the Rust backend, manifest
  and ZIP validation, signed extension installs.
- Custom unsigned extensions are blocked by default
  (`xpinstall.signatures.required=true`). Temporary install is possible only
  after an explicit confirmation and lasts until restart.
- Local backend on `127.0.0.1`, ephemeral per-launch port, bearer token kept in
  memory and the child process environment (never written to disk).
- No telemetry, studies, sponsored content, or custom updater.

## Requirements

- Windows 10/11 x64.
- To build Gecko: MozillaBuild, Visual Studio Build Tools (MSVC), Python 3.12,
  Rust, and about 40 GB of free disk space. Exact versions and paths:
  [docs/BUILD.md](docs/BUILD.md).
- To build only the Rust parts: Rust stable and the MSVC linker.

## Quick build

```powershell
# 1. Rust backend + portable launcher
cargo build --release -p amis-backend
cargo build --release -p amis-portable

# 2. Copy the application sources into the Gecko tree
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\sync-app.ps1

# 3. Build the Gecko application (slow; requires a prepared obj-amis)
cd F:\gecko\firefox
cmd /c "mach.cmd build"

# 4. Package the portable build
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\make-portable.ps1
```

Details: [docs/BUILD.md](docs/BUILD.md) and [docs/RELEASE.md](docs/RELEASE.md).

## Run

```powershell
F:\gecko\AmisBrowser.exe
```

The portable launcher extracts the payload to
`%LOCALAPPDATA%\AmisBrowser\app-<build-id>` and starts `amis.exe` without a
console window. The default profile lives in
`%APPDATA%\Amis\Amis\Profiles\...`.

For debugging, you can run `dist\bin\amis.exe` directly. The console window
stays visible and backend logs are available in the console.

## Repository layout

```text
crates/
  amis-backend/     Rust backend: loopback HTTP/JSON, store, XPI, SQLite, adblock
  portable/         Portable launcher (payload extraction, console-free start)
  url-engine/       Small Rust URL normalization module (experimental)
gecko-app/
  amis/             Gecko application sources: app, chrome, components, branding
  mozconfig         Build configuration
scripts/            Build, sync, packaging, and environment checks
docs/               Architecture, build, release, privacy
assets/             Icons and images
ui/                 Experimental userChrome styles (not part of the build)
```

## Security

Summary:

- The backend listens only on `127.0.0.1`, checks the exact `Host` and `Origin`,
  and requires a bearer token. The token is generated with a CSPRNG and is never
  written to disk.
- Each launch gets a separate backend process on an ephemeral port. The
  `instance-<pid>-<random>.port` file contains only the port, PID, and start
  time.
- XPI downloads are size-capped; ZIP paths, entry counts, and unpacked sizes are
  validated; manifest reads are bounded.
- Unsigned permanent installs are disabled by default. Temporary installs
  require explicit user confirmation.
- **Preview limitation:** e10s and sandboxing are disabled because the minimal
  launcher does not ship the Windows sandbox broker. This is a deliberate
  trade-off to keep the Alpha working; see [SECURITY.md](SECURITY.md).

If you find a vulnerability, do not open a public issue with an exploit.
Contacts and rules are in [SECURITY.md](SECURITY.md).

## License and third-party components

- Project code: MPL-2.0; full text in [LICENSE](LICENSE).
- Gecko/Firefox: MPL-2.0 and other Mozilla licenses; see [NOTICE.txt](NOTICE.txt).
- Rust dependencies: see [THIRD_PARTY_NOTICES.txt](THIRD_PARTY_NOTICES.txt);
  licenses are in [docs/THIRD_PARTY_LICENSES.md](docs/THIRD_PARTY_LICENSES.md);
  exact versions are in [Cargo.lock](Cargo.lock).
- Gecko revision and local patches: [GECKO_REVISION.txt](GECKO_REVISION.txt);
  full manifest: [docs/GECKO_PATCHES.md](docs/GECKO_PATCHES.md).
- Privacy: [docs/PRIVACY.md](docs/PRIVACY.md).
- Build and release: [docs/BUILD.md](docs/BUILD.md),
  [docs/RELEASE.md](docs/RELEASE.md).
- Code signing is not enabled yet; releases are unsigned. See
  [docs/CODE_SIGNING.md](docs/CODE_SIGNING.md).
