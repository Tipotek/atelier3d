#!/usr/bin/env bash
# Installe le moteur 3D de secours TripoSR sur processeur (~3,2 Go, sans GPU, sans cle).
set -euo pipefail
DIR="${ATELIER_TRIPOSR_DIR:-$HOME/.local/share/atelier3d/triposr}"
echo "Installation des bibliotheques Python (utilisateur)..."
python3 -m pip install --user --upgrade torch --index-url https://download.pytorch.org/whl/cpu
python3 -m pip install --user transformers trimesh scikit-image omegaconf einops pillow numpy
mkdir -p "$DIR/ckpt"
if [ ! -d "$DIR/tsr" ]; then
  echo "Telechargement du code TripoSR..."
  curl -L -o /tmp/triposr-src.tar.gz https://github.com/VAST-AI-Research/TripoSR/archive/refs/heads/main.tar.gz
  tar xzf /tmp/triposr-src.tar.gz -C "$DIR" --strip-components=1
  rm -f /tmp/triposr-src.tar.gz
fi
if [ ! -f "$DIR/ckpt/model.ckpt" ]; then
  echo "Telechargement des poids TripoSR (1,7 Go)..."
  curl -L -o "$DIR/ckpt/model.ckpt" https://huggingface.co/stabilityai/TripoSR/resolve/main/model.ckpt
  curl -L -o "$DIR/ckpt/config.yaml" https://huggingface.co/stabilityai/TripoSR/resolve/main/config.yaml
fi
echo "TripoSR pret dans $DIR"
echo "Verifier : python3 -c \"import torch, transformers, trimesh, skimage; print('ok')\""
