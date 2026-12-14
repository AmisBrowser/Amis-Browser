# Creates the Amis Browser icon and a desktop shortcut.
# Usage: powershell -NoProfile -ExecutionPolicy Bypass -File scripts\make-shortcut.ps1

$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing

$root = Split-Path -Parent $PSScriptRoot
$assets = Join-Path $root "assets"
New-Item -ItemType Directory -Force $assets | Out-Null
$icoPath = Join-Path $assets "amis.ico"

# ---------- draw the icon ----------
$size = 256
$bmp = New-Object System.Drawing.Bitmap($size, $size)
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
$g.Clear([System.Drawing.Color]::Transparent)

function New-RoundedPath([int]$s, [int]$r) {
    $p = New-Object System.Drawing.Drawing2D.GraphicsPath
    $d = $r * 2
    $p.AddArc(0, 0, $d, $d, 180, 90)
    $p.AddArc($s - $d, 0, $d, $d, 270, 90)
    $p.AddArc($s - $d, $s - $d, $d, $d, 0, 90)
    $p.AddArc(0, $s - $d, $d, $d, 90, 90)
    $p.CloseFigure()
    return $p
}

$radius = 58
$path = New-RoundedPath $size $radius
$g.SetClip($path)

# dark base
$base = New-Object System.Drawing.Drawing2D.LinearGradientBrush(
    (New-Object System.Drawing.Point(0, 0)),
    (New-Object System.Drawing.Point(0, $size)),
    [System.Drawing.Color]::FromArgb(255, 11, 11, 25),
    [System.Drawing.Color]::FromArgb(255, 7, 7, 15))
$g.FillRectangle($base, 0, 0, $size, $size)

# blue aurora
$blue = New-Object System.Drawing.Drawing2D.GraphicsPath
$blue.AddEllipse(-70, -90, 260, 260)
$blueBrush = New-Object System.Drawing.Drawing2D.PathGradientBrush($blue)
$blueBrush.CenterColor = [System.Drawing.Color]::FromArgb(210, 91, 140, 255)
$blueBrush.SurroundColors = @([System.Drawing.Color]::FromArgb(0, 91, 140, 255))
$g.FillPath($blueBrush, $blue)

# violet aurora
$violet = New-Object System.Drawing.Drawing2D.GraphicsPath
$violet.AddEllipse(90, 10, 260, 260)
$violetBrush = New-Object System.Drawing.Drawing2D.PathGradientBrush($violet)
$violetBrush.CenterColor = [System.Drawing.Color]::FromArgb(190, 180, 92, 255)
$violetBrush.SurroundColors = @([System.Drawing.Color]::FromArgb(0, 180, 92, 255))
$g.FillPath($violetBrush, $violet)

# amis highlight
$shine = New-Object System.Drawing.Drawing2D.LinearGradientBrush(
    (New-Object System.Drawing.Point(0, 0)),
    (New-Object System.Drawing.Point(0, 130)),
    [System.Drawing.Color]::FromArgb(90, 255, 255, 255),
    [System.Drawing.Color]::FromArgb(0, 255, 255, 255))
$g.FillEllipse($shine, 30, 18, 196, 110)

$g.ResetClip()

# border
$border = New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb(60, 255, 255, 255), 2)
$g.DrawPath($border, $path)

# letter A
$font = New-Object System.Drawing.Font("Segoe UI", 118, [System.Drawing.FontStyle]::Bold, [System.Drawing.GraphicsUnit]::Pixel)
$fmt = New-Object System.Drawing.StringFormat
$fmt.Alignment = [System.Drawing.StringAlignment]::Center
$fmt.LineAlignment = [System.Drawing.StringAlignment]::Center
$g.DrawString("A", $font, [System.Drawing.Brushes]::White, (New-Object System.Drawing.RectangleF(0, 0, $size, $size)), $fmt)

$g.Dispose()

# ---------- wrap PNG into ICO ----------
$ms = New-Object System.IO.MemoryStream
$bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
$png = $ms.ToArray()
$bmp.Dispose()

$fs = [System.IO.File]::Create($icoPath)
$bw = New-Object System.IO.BinaryWriter($fs)
$bw.Write([UInt16]0)          # reserved
$bw.Write([UInt16]1)          # type: icon
$bw.Write([UInt16]1)          # image count
$bw.Write([Byte]0)            # width 256
$bw.Write([Byte]0)            # height 256
$bw.Write([Byte]0)            # palette
$bw.Write([Byte]0)            # reserved
$bw.Write([UInt16]1)          # planes
$bw.Write([UInt16]32)         # bpp
$bw.Write([UInt32]$png.Length)
$bw.Write([UInt32]22)         # offset
$bw.Write($png)
$bw.Close()

# ---------- desktop shortcut ----------
$desktop = [Environment]::GetFolderPath("Desktop")
$lnk = Join-Path $desktop "Amis Browser.lnk"
$exe = "F:\gecko\firefox\obj-amis\dist\bin\amis.exe"

$shell = New-Object -ComObject WScript.Shell
$shortcut = $shell.CreateShortcut($lnk)
$shortcut.TargetPath = $exe
$shortcut.WorkingDirectory = "F:\gecko\firefox\obj-amis\dist\bin"
$shortcut.IconLocation = "$icoPath,0"
$shortcut.Description = "Amis Browser - Gecko shell"
$shortcut.Save()

Write-Host "icon:      $icoPath"
Write-Host "shortcut:  $lnk"
Write-Host "target:    $exe (appears after the first successful build)"
