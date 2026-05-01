#!/usr/bin/env bash
# build-packages.sh — Construit le .deb et l'AppImage pour distribution.
# Sortie : dist/session-timeline_<version>_amd64.deb et dist/Session_Timeline-x86_64.AppImage
set -e

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

echo "▶ Compilation release…"
cargo build --release

echo "▶ Build .deb…"
if ! command -v cargo-deb >/dev/null; then
  echo "  ↪ Installation de cargo-deb…"
  cargo install cargo-deb
fi
cargo deb
DEB_OUT=$(ls -t target/debian/*.deb | head -1)
cp "$DEB_OUT" dist/

echo "▶ Build AppImage…"
mkdir -p tools
if [ ! -f tools/linuxdeploy ]; then
  echo "  ↪ Téléchargement de linuxdeploy…"
  wget -q https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-x86_64.AppImage \
    -O tools/linuxdeploy
  chmod +x tools/linuxdeploy
fi

rm -rf AppDir Session_Timeline-x86_64.AppImage
./tools/linuxdeploy \
  --appdir AppDir \
  --executable target/release/session-timeline \
  --desktop-file dist/system/session-timeline.desktop \
  --icon-file assets/session-timeline.svg \
  --output appimage

mv Session_Timeline-x86_64.AppImage dist/
rm -rf AppDir

echo
echo "✓ Paquets construits :"
ls -lh dist/*.deb dist/*.AppImage
