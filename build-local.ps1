param(
    [ValidateSet("dev", "build", "check")]
    [string]$Mode = "dev"
)

$ErrorActionPreference = "Stop"
$SourceDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$BuildDir = Join-Path $env:LOCALAPPDATA "ZeroLauncher-build"

Write-Host "Sincronizando código-fonte para disco local NTFS ($BuildDir)..." -ForegroundColor Cyan
New-Item -ItemType Directory -Force $BuildDir | Out-Null

# Robocopy exit codes 0-7 indicate success
robocopy $SourceDir $BuildDir /MIR /XD node_modules target dist .git /NFL /NDL /NJH /NJS /NC /NS | Out-Null
if ($LASTEXITCODE -gt 7) {
    throw "Falha ao sincronizar arquivos com robocopy (código $LASTEXITCODE)."
}

$env:Path = "C:\Program Files\nodejs;$env:USERPROFILE\.cargo\bin;$env:Path"
Set-Location $BuildDir

if (-not (Test-Path (Join-Path $BuildDir "node_modules"))) {
    Write-Host "Instalando dependências npm..." -ForegroundColor Cyan
    npm.cmd install
}

switch ($Mode) {
    "dev" {
        Write-Host "Iniciando ZeroLauncher em modo desenvolvimento..." -ForegroundColor Green
        npm.cmd run tauri -- dev
    }
    "build" {
        Write-Host "Compilando ZeroLauncher (release)..." -ForegroundColor Green
        npm.cmd run tauri -- build
        $ReleaseOut = Join-Path $SourceDir "release-output"
        New-Item -ItemType Directory -Force $ReleaseOut | Out-Null
        $ExePath = Join-Path $BuildDir "src-tauri\target\release\zerolauncher.exe"
        if (Test-Path $ExePath) {
            Copy-Item $ExePath (Join-Path $ReleaseOut "ZeroLauncher.exe") -Force
            Write-Host "Executável copiado para: $ReleaseOut\ZeroLauncher.exe" -ForegroundColor Green
        }
        $NsisDir = Join-Path $BuildDir "src-tauri\target\release\bundle\nsis"
        if (Test-Path $NsisDir) {
            Copy-Item "$NsisDir\*.exe" $ReleaseOut -Force -ErrorAction SilentlyContinue
        }
    }
    "check" {
        npm.cmd run build
        Set-Location (Join-Path $BuildDir "src-tauri")
        cargo test
    }
}
