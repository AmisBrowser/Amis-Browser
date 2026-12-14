# Copies the Amis application sources into the Gecko tree.
# The copy in glass-browser\gecko-app\amis is the source of truth.
# Usage: powershell -NoProfile -ExecutionPolicy Bypass -File scripts\sync-app.ps1
$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $PSScriptRoot
$src = Join-Path $root "gecko-app\amis"
$dst = "F:\gecko\firefox\amis"

if (-not (Test-Path "F:\gecko\firefox\mach")) {
    throw "Gecko tree not found at F:\gecko\firefox"
}

if (Test-Path $dst) {
    Remove-Item -Recurse -Force $dst
}
Copy-Item -Recurse -Force $src $dst

# mozconfig lives in the tree root.
Copy-Item -Force (Join-Path $root "gecko-app\mozconfig") "F:\gecko\firefox\mozconfig"

Write-Host "app:      $dst"
Write-Host "mozconfig F:\gecko\firefox\mozconfig"
