# One-time (or after a tree update) toolchain setup for building Amis.
# Installs MSVC/Windows SDK if missing and downloads the Gecko toolchains
# (clang, nasm, node, ...) for the current revision.
# Usage: powershell -NoProfile -ExecutionPolicy Bypass -File scripts\bootstrap-amis.ps1
$ErrorActionPreference = "Stop"
$env:MOZBUILD_STATE_PATH = "F:\mozbuild"
$env:PYTHONUTF8 = "1"
$env:PYTHONIOENCODING = "utf-8"
$env:PIP_INDEX_URL = "https://pypi.tuna.tsinghua.edu.cn/simple"
$env:PIP_TRUSTED_HOST = "pypi.tuna.tsinghua.edu.cn"
$env:PIP_RETRIES = "10"
$env:PIP_TIMEOUT = "60"
$tree = "F:\gecko\firefox"

Push-Location $tree
try {
    py -3.12 mach --no-interactive bootstrap --application-choice=browser
    if ($LASTEXITCODE -ne 0) { throw "bootstrap failed" }
} finally {
    Pop-Location
}
