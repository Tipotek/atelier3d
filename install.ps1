# Installe Atelier3D pour l'utilisateur courant (Windows x64).
# Usage : powershell -ExecutionPolicy Bypass -File .\install.ps1
$ErrorActionPreference = "Stop"
$Here = Split-Path -Parent $MyInvocation.MyCommand.Path
$Prefix = if ($env:ATELIER_PREFIX) { $env:ATELIER_PREFIX } else { Join-Path $env:LOCALAPPDATA "Atelier3D" }
$Bin = Join-Path $Prefix "bin"
$Share = Join-Path $Prefix "share"
New-Item -ItemType Directory -Force -Path $Bin, (Join-Path $Share "tools") | Out-Null

Write-Host "[1/4] Programme atelier3d"
$exe = Join-Path $Bin "atelier3d.exe"
$prebuilt = Join-Path $Here "bin\windows\atelier3d.exe"
if (Test-Path $prebuilt) {
  Copy-Item $prebuilt $exe -Force
} else {
  if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    Write-Host "Rust (cargo) est absent. Installez-le depuis https://rustup.rs (ou 'winget install Rustlang.Rustup'), puis relancez ce script."
    exit 1
  }
  Push-Location $Here
  cargo build --release
  Pop-Location
  Copy-Item (Join-Path $Here "target\release\atelier3d.exe") $exe -Force
}

Write-Host "[2/4] Sculta"
$sculta = Join-Path $Bin "sculta.exe"
if (-not (Test-Path $sculta)) {
  $zip = Join-Path $env:TEMP "sculta-windows-x86_64.zip"
  $dir = Join-Path $env:TEMP "sculta-win"
  Write-Host "  Telechargement de Sculta v0.4.7..."
  Invoke-WebRequest -Uri "https://github.com/wrong-nebula/sculta/releases/download/v0.4.7/sculta-windows-x86_64.zip" -OutFile $zip
  if (Test-Path $dir) { Remove-Item $dir -Recurse -Force }
  Expand-Archive -Path $zip -DestinationPath $dir -Force
  $found = Get-ChildItem $dir -Recurse -Filter "sculta.exe" | Select-Object -First 1
  if ($found) { Copy-Item $found.FullName $sculta -Force } else { Write-Host "  ATTENTION : sculta.exe introuvable dans l'archive." }
}

Write-Host "[3/4] Outils et lanceur"
Copy-Item (Join-Path $Here "tools\triposr_cpu.py") (Join-Path $Share "tools\triposr_cpu.py") -Force
Copy-Item (Join-Path $Here "start.bat") (Join-Path $Prefix "start.bat") -Force
Copy-Item (Join-Path $Here "setup_triposr.ps1") (Join-Path $Prefix "setup_triposr.ps1") -Force

Write-Host "[4/4] Verification"
& $exe --version
if (Test-Path $sculta) { & $sculta --version }
Write-Host ""
Write-Host "Installation terminee dans $Prefix"
Write-Host "Lancer  : $Prefix\start.bat   puis ouvrir http://localhost:3003"
Write-Host "TripoSR : powershell -ExecutionPolicy Bypass -File `"$Prefix\setup_triposr.ps1`"  (optionnel, ~3,2 Go, sans GPU)"
