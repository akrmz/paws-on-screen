# PawsOnScreen one-line installer for Windows 10/11 (PowerShell).
# Usage:
#   irm https://raw.githubusercontent.com/akrmz/paws-on-screen/main/scripts/install.ps1 | iex
# Portable install (no installer UI, extracts to %LOCALAPPDATA%\PawsOnScreen):
#   $env:PAWS_PORTABLE = "1"; irm https://raw.githubusercontent.com/akrmz/paws-on-screen/main/scripts/install.ps1 | iex

$ErrorActionPreference = 'Stop'

$Repo = 'akrmz/paws-on-screen'
$AppName = 'PawsOnScreen'
$ApiUrl = "https://api.github.com/repos/$Repo/releases/latest"

Write-Host "==> Fetching latest $AppName release info..." -ForegroundColor Cyan
$Headers = @{ 'User-Agent' = 'PawsOnScreen-Installer' }
$Release = Invoke-RestMethod -Uri $ApiUrl -Headers $Headers
$Tag = $Release.tag_name
if (-not $Tag) { throw "Could not determine the latest release tag from GitHub." }
$Ver = $Tag.TrimStart('v')
$Portable = ($env:PAWS_PORTABLE -eq '1') -or ($env:PAWS_PORTABLE -eq 'true')

if ($Portable) {
    $Asset = "$AppName-$Ver-windows-x86_64.zip"
} else {
    $Asset = "$AppName-$Ver-windows-x86_64.exe"
}

$BaseUrl = "https://github.com/$Repo/releases/download/$Tag"
$TmpDir = Join-Path ([System.IO.Path]::GetTempPath()) ("paws-on-screen-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force -Path $TmpDir | Out-Null

try {
    $FilePath = Join-Path $TmpDir $Asset
    $SumsPath = Join-Path $TmpDir 'SHA256SUMS'

    Write-Host "==> Downloading $Asset ($Tag)..." -ForegroundColor Cyan
    Invoke-WebRequest -Uri "$BaseUrl/$Asset" -OutFile $FilePath -UseBasicParsing

    try {
        Invoke-WebRequest -Uri "$BaseUrl/SHA256SUMS" -OutFile $SumsPath -UseBasicParsing
        $Line = Get-Content $SumsPath | Where-Object { $_ -match ([regex]::Escape($Asset) + '$') } | Select-Object -First 1
        if ($Line) {
            $Expected = ($Line -split '\s+')[0].ToLowerInvariant()
            $Actual = (Get-FileHash -Path $FilePath -Algorithm SHA256).Hash.ToLowerInvariant()
            if ($Expected -ne $Actual) {
                throw "SHA256 mismatch for $Asset! Expected $Expected, got $Actual."
            }
            Write-Host "==> Checksum verified (SHA256 OK)." -ForegroundColor Green
        }
    } catch {
        if ($_.Exception.Message -like 'SHA256 mismatch*') { throw }
        Write-Host "==> Warning: could not verify SHA256SUMS; continuing." -ForegroundColor Yellow
    }

    if ($Portable) {
        $Dest = Join-Path $env:LOCALAPPDATA $AppName
        New-Item -ItemType Directory -Force -Path $Dest | Out-Null
        Expand-Archive -Path $FilePath -DestinationPath $Dest -Force
        Write-Host "==> $AppName $Tag extracted to $Dest" -ForegroundColor Green
        $Exe = Join-Path $Dest 'paws-on-screen.exe'
        if (Test-Path $Exe) {
            Write-Host "==> Launching $AppName..." -ForegroundColor Cyan
            Start-Process $Exe
        }
    } else {
        Write-Host "==> Launching per-user installer (no admin required)..." -ForegroundColor Cyan
        Start-Process -FilePath $FilePath -Wait
        Write-Host "==> Done! Enjoy $AppName $Tag." -ForegroundColor Green
    }

    Write-Host "Tip: Right-click any pet for the Quick Menu, or press Ctrl+Alt+M." -ForegroundColor DarkGray
} finally {
    Remove-Item -Path $TmpDir -Recurse -Force -ErrorAction SilentlyContinue
}
