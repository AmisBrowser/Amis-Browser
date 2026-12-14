# Builds the single-file portable Amis Browser launcher.
#
# The output is one .exe: it contains the portable Rust launcher, a ZIP of
# dist/bin, and a 32-byte footer. On first run it extracts to
# %LOCALAPPDATA%\AmisBrowser\app-<build-id> and starts amis.exe.
#
# Usage:
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts\make-portable.ps1
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts\make-portable.ps1 -Out F:\AmisBrowser.exe

param(
    [string]$Dist = "F:\gecko\firefox\obj-amis\dist\bin",
    [string]$Out = "F:\gecko\AmisBrowser.exe",
    [switch]$SkipLauncherBuild
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$launcher = Join-Path $root "target\release\amis-portable.exe"
$work = "F:\gecko\amis-package"
$archive = Join-Path $work "payload.zip"

if (-not (Test-Path (Join-Path $Dist "amis.exe"))) {
    throw "amis.exe not found in $Dist - build Amis first with scripts\build-amis.ps1"
}

New-Item -ItemType Directory -Force $work | Out-Null
New-Item -ItemType Directory -Force (Split-Path -Parent $Out) | Out-Null

if (-not $SkipLauncherBuild) {
    cargo build --release -p amis-portable --manifest-path (Join-Path $root "Cargo.toml")
    if ($LASTEXITCODE -ne 0) { throw "portable launcher build failed" }
}
if (-not (Test-Path $launcher)) {
    throw "portable launcher not found at $launcher"
}

# Rust backend: catalog, XPI download/validation, custom extensions, SQLite,
# adblock and moderation queue. It is started by amis.js from <app>/amis/bin.
Write-Host "building amis-backend ..."
cargo build --release -p amis-backend --manifest-path (Join-Path $root "Cargo.toml")
if ($LASTEXITCODE -ne 0) { throw "amis-backend build failed" }
$backendSrc = Join-Path $root "target\release\amis-backend.exe"
$backendDst = Join-Path $Dist "amis\bin"
New-Item -ItemType Directory -Force $backendDst | Out-Null
Copy-Item -Force $backendSrc (Join-Path $backendDst "amis-backend.exe")
Write-Host "backend:   $(Join-Path $backendDst 'amis-backend.exe')"

if (Test-Path $archive) {
    Remove-Item -Force $archive
}

Write-Host "packing $Dist ..."
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
$excludeNames = @(
    '.lldbinit',
    '.mkdir.done',
    'certutil.exe',
    'pk12util.exe',
    'signmar.exe',
    'xpcshell.exe',
    'zucchini.exe',
    'logalloc-replay.exe',
    'updater.exe',
    'maintenanceservice.exe',
    'maintenanceservice_installer.exe',
    'pingsender.exe',
    'default-browser-agent.exe'
)
$excludeDirs = @('gmp-fake', 'gmp-fakeopenh264')

$zip = [System.IO.Compression.ZipFile]::Open($archive, [System.IO.Compression.ZipArchiveMode]::Create)
try {
    $distFull = (Resolve-Path $Dist).Path
    Get-ChildItem $Dist -Recurse -File | Where-Object {
        $name = $_.Name.ToLowerInvariant()
        $rel = $_.FullName.Substring($distFull.Length).TrimStart('\', '/')
        $parts = $rel -split '[\\/]'
        $inExcludedDir = $false
        foreach ($p in $parts) { if ($excludeDirs -contains $p.ToLowerInvariant()) { $inExcludedDir = $true; break } }
        (-not $inExcludedDir) -and
        $_.Extension -notin @('.pdb', '.ilk', '.exp', '.lib') -and
        $excludeNames -notcontains $name -and
        (-not $name.EndsWith('.testbak')) -and
        (-not $name.EndsWith('.noopbackup'))
    } | ForEach-Object {
        $rel = $_.FullName.Substring($distFull.Length).TrimStart('\', '/')
        [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile(
            $zip,
            $_.FullName,
            $rel,
            [System.IO.Compression.CompressionLevel]::Optimal
        ) | Out-Null
    }
} finally {
    $zip.Dispose()
}

$launcherBytes = [System.IO.File]::ReadAllBytes($launcher)
$archiveBytes = [System.IO.File]::ReadAllBytes($archive)
$buildId = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds()

$outStream = [System.IO.File]::Create($Out)
try {
    $writer = New-Object System.IO.BinaryWriter($outStream)
    $writer.Write($launcherBytes)
    $writer.Write($archiveBytes)
    $writer.Write([System.Text.Encoding]::ASCII.GetBytes("AMISPKG1"))
    $writer.Write([UInt64]$launcherBytes.Length)
    $writer.Write([UInt64]$archiveBytes.Length)
    $writer.Write([UInt64]$buildId)
    $writer.Close()
} finally {
    $outStream.Dispose()
}

$sizeMb = [math]::Round((Get-Item $Out).Length / 1MB, 1)
Write-Host "portable:  $Out ($sizeMb MB)"
Write-Host "launcher:  $launcher"
Write-Host "archive:   $archive"
Write-Host "build id:  $buildId"
