#!/usr/bin/env bash
# Lance Atelier3D (interface web + API) sur http://localhost:3003
# Variables utiles : PORT, ATELIER_MESH_BACKEND=trellis|triposr|mock,
#   ATELIER_IMAGE_BACKEND=horde|cloudflare|mold|mock, ATELIER_TEXT_BACKEND=openai|mock
set -euo pipefail
PREFIX="__PREFIX__"
BIN="$PREFIX/bin"
SHARE="$PREFIX/share/atelier3d"
if [ ! -x "$BIN/atelier3d" ]; then
  # Lance depuis le dossier non installe (dist/atelier3d-0.1.0).
  HERE="$(cd "$(dirname "$0")" && pwd)"
  BIN="$HERE/bin/linux"
  SHARE="$HERE"
  [ -x "$BIN/atelier3d" ] || BIN="$HERE/target/release"
fi
export PATH="$BIN:$PATH"
export ATELIER_IMAGE_BACKEND="${ATELIER_IMAGE_BACKEND:-horde}"
export ATELIER_TEXT_BACKEND="${ATELIER_TEXT_BACKEND:-mock}"
export ATELIER_MESH_BACKEND="${ATELIER_MESH_BACKEND:-triposr}"
export ATELIER_TRIPOSR_DIR="${ATELIER_TRIPOSR_DIR:-$HOME/.local/share/atelier3d/triposr}"
export ATELIER_TRIPOSR_SCRIPT="${ATELIER_TRIPOSR_SCRIPT:-$SHARE/tools/triposr_cpu.py}"
export ATELIER_TRIPOSR_RES="${ATELIER_TRIPOSR_RES:-128}"
export ATELIER_PYTHON="${ATELIER_PYTHON:-python3}"
export ATELIER_SCULTA_BIN="${ATELIER_SCULTA_BIN:-$BIN/sculta}"
PORT="${PORT:-3003}"
WORK="${ATELIER_WORKDIR:-$HOME/Atelier3D}"
mkdir -p "$WORK"
cd "$WORK"
echo "Atelier3D : http://localhost:$PORT  (donnees : $WORK/projects)"
echo "  image=$ATELIER_IMAGE_BACKEND  3D=$ATELIER_MESH_BACKEND  texte=$ATELIER_TEXT_BACKEND"
exec "$BIN/atelier3d" serve --port "$PORT"
