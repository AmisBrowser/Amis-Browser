# Amis Browser - Gecko build prerequisites check.
# Usage: powershell -NoProfile -ExecutionPolicy Bypass -File scripts\check-prereqs.ps1

$ErrorActionPreference = "Continue"
$ok = $true

function Check([string]$name, [bool]$cond, [string]$detail) {
    if ($cond) {
        Write-Host ("OK   {0,-20} {1}" -f $name, $detail) -ForegroundColor Green
    } else {
        Write-Host ("FAIL {0,-20} {1}" -f $name, $detail) -ForegroundColor Red
        $script:ok = $false
    }
}

$best = Get-PSDrive -PSProvider FileSystem | Sort-Object Free -Descending | Select-Object -First 1
$freeGb = [math]::Round($best.Free / 1GB, 1)
Check "Disk space" ($freeGb -ge 80) ("best drive {0}: {1} GB free (need >= 80 GB for a Gecko build)" -f $best.Name, $freeGb)

$git = Get-Command git -ErrorAction SilentlyContinue
Check "git" ($null -ne $git) $(if ($git) { (& git --version) } else { "not found" })

$py = Get-Command python -ErrorAction SilentlyContinue
Check "python" ($null -ne $py) $(if ($py) { (& python --version 2>&1 | Out-String).Trim() } else { "not found" })

$cargo = Get-Command cargo -ErrorAction SilentlyContinue
Check "cargo (Rust)" ($null -ne $cargo) $(if ($cargo) { (& cargo --version) } else { "not found" })

$vswhere = Join-Path ${env:ProgramFiles(x86)} "Microsoft Visual Studio\Installer\vswhere.exe"
$vsPath = $null
if (Test-Path $vswhere) {
    $vsPath = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
}
Check "MSVC / Win SDK" ([bool]$vsPath) $(if ($vsPath) { $vsPath } else { "install Visual Studio Build Tools (admin required)" })

if ($ok) {
    Write-Host "`nAll prerequisites present." -ForegroundColor Green
    exit 0
} else {
    Write-Host "`nMissing prerequisites - fix the FAIL lines above." -ForegroundColor Yellow
    exit 1
}
