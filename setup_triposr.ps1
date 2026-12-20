# Installe le moteur 3D de secours TripoSR sur processeur (~3,2 Go, sans GPU, sans cle).
# Usage : powershell -ExecutionPolicy Bypass -File .\setup_triposr.ps1
$ErrorActionPreference = "Stop"
$Dir = if ($env:ATELIER_TRIPOSR_DIR) { $env:ATELIER_TRIPOSR_DIR } else { Join-Path $env:LOCALAPPDATA "Atelier3D\triposr" }
if (-not (Get-Command python -ErrorAction SilentlyContinue)) {
  Write-Host "Python 3 est absent. Installez-le depuis https://www.python.org/downloads/ (cocher 'Add python.exe to PATH'), puis relancez ce script."
  exit 1
}
Write-Host "Installation des bibliotheques Python (utilisateur)..."
python -m pip install --user --upgrade torch --index-url https://download.pytorch.org/whl/cpu
python -m pip install --user transformers trimesh scikit-image omegaconf einops pillow numpy
New-Item -ItemType Directory -Force -Path (Join-Path $Dir "ckpt") | Out-Null
if (-not (Test-Path (Join-Path $Dir "tsr"))) {
  Write-Host "Telechargement du code TripoSR..."
  $z = Join-Path $env:TEMP "triposr-main.zip"
  $x = Join-Path $env:TEMP "triposr-src"
  Invoke-WebRequest -Uri "https://github.com/VAST-AI-Research/TripoSR/archive/refs/heads/main.zip" -OutFile $z
  if (Test-Path $x) { Remove-Item $x -Recurse -Force }
  Expand-Archive -Path $z -DestinationPath $x -Force
  Copy-Item (Join-Path $x "TripoSR-main\*") $Dir -Recurse -Force
}
$ckpt = Join-Path $Dir "ckpt\model.ckpt"
if (-not (Test-Path $ckpt)) {
  Write-Host "Telechargement des poids TripoSR (1,7 Go)..."
  Invoke-WebRequest -Uri "https://huggingface.co/stabilityai/TripoSR/resolve/main/model.ckpt" -OutFile $ckpt
  Invoke-WebRequest -Uri "https://huggingface.co/stabilityai/TripoSR/resolve/main/config.yaml" -OutFile (Join-Path $Dir "ckpt\config.yaml")
}
Write-Host "TripoSR pret dans $Dir"
