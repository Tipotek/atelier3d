#!/usr/bin/env bash
# Installe Atelier3D pour l'utilisateur courant (Linux x86_64).
# Usage : ./install.sh                 -> dans ~/.local
#         PREFIX=/opt/atelier ./install.sh
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
PREFIX="${PREFIX:-$HOME/.local}"
BIN="$PREFIX/bin"
SHARE="$PREFIX/share/atelier3d"
mkdir -p "$BIN" "$SHARE/tools"

echo "[1/4] Programme atelier3d"
if [ -x "$HERE/bin/linux/atelier3d" ]; then
  cp "$HERE/bin/linux/atelier3d" "$BIN/atelier3d"
else
  echo "  binaire absent : compilation avec cargo (Rust requis)"
  (cd "$HERE" && cargo build --release)
  cp "$HERE/target/release/atelier3d" "$BIN/atelier3d"
fi
chmod +x "$BIN/atelier3d"

echo "[2/4] Sculta"
if [ -x "$HERE/bin/linux/sculta" ]; then
  cp "$HERE/bin/linux/sculta" "$BIN/sculta"
  chmod +x "$BIN/sculta"
elif command -v sculta >/dev/null 2>&1; then
  echo "  sculta deja installe : $(command -v sculta)"
else
  echo "  ATTENTION : sculta absent. Voir INSTALLATION.md (section Sculta)."
fi

echo "[3/4] Outils et lanceur"
cp "$HERE/tools/triposr_cpu.py" "$SHARE/tools/triposr_cpu.py"
cp "$HERE/start.sh" "$BIN/atelier3d-start"
chmod +x "$BIN/atelier3d-start"
sed -i "s|__PREFIX__|$PREFIX|g" "$BIN/atelier3d-start"

echo "[4/4] Verification"
"$BIN/atelier3d" --version
if [ -x "$BIN/sculta" ]; then "$BIN/sculta" --version; fi
echo
echo "Installation terminee."
echo "  Lancer  : $BIN/atelier3d-start   puis ouvrir http://localhost:3003"
echo "  TripoSR : $HERE/setup_triposr.sh  (optionnel, ~3,2 Go, sans GPU)"
