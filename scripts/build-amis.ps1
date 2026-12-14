# Build Amis Browser from the Gecko tree.
# Usage: powershell -NoProfile -ExecutionPolicy Bypass -File scripts\build-amis.ps1 [-Run]
param(
    [switch]$Run
)

$ErrorActionPreference = "Stop"
$env:MOZBUILD_STATE_PATH = "F:\mozbuild"
$env:PYTHONUTF8 = "1"
$env:PYTHONIOENCODING = "utf-8"
$tree = "F:\gecko\firefox"

Push-Location $tree
try {
    # Gecko's mach supports Python 3.9-3.12; 3.12 is installed here.
    py -3.12 mach --no-interactive configure
    if ($LASTEXITCODE -ne 0) { throw "configure failed" }

    py -3.12 mach build
    if ($LASTEXITCODE -ne 0) { throw "build failed" }

    # Rust backend (store/XPI/SQLite/adblock). amis.js starts it from
    # <app>/amis/bin/amis-backend.exe; keep it next to the built app.
    $root = Split-Path -Parent $PSScriptRoot
    cargo build --release -p amis-backend --manifest-path (Join-Path $root "Cargo.toml")
    if ($LASTEXITCODE -ne 0) { throw "amis-backend build failed" }
    $backendDst = Join-Path $tree "obj-amis\dist\bin\amis\bin"
    New-Item -ItemType Directory -Force $backendDst | Out-Null
    Copy-Item -Force (Join-Path $root "target\release\amis-backend.exe") (Join-Path $backendDst "amis-backend.exe")

    if ($Run) {
        py -3.12 mach run
    }
} finally {
    Pop-Location
}
