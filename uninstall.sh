#!/usr/bin/env bash
# uninstall.sh — Retire Session Timeline du menu système (équivalent CLI du wrapper GUI).
set -euo pipefail

case "$HOME" in
  ""|[!/]*)
    echo "Erreur : HOME doit être un chemin absolu (HOME=$HOME)" >&2
    exit 1
    ;;
  *[\"\'\`\$\\]*|*$'\n'*|*$'\r'*|*$'\t'*)
    echo "Erreur : HOME contient des caractères non sûrs (HOME=$HOME)" >&2
    exit 1
    ;;
esac

APP_ID="session-timeline"

systemctl --user disable --now screen-state-tracker.service 2>/dev/null || true
rm -f "$HOME/.config/systemd/user/screen-state-tracker.service"
rm -f "$HOME/.local/bin/screen-state-tracker"
systemctl --user daemon-reload 2>/dev/null || true

rm -f "$HOME/.local/share/applications/$APP_ID.desktop"
rm -f "$HOME/.local/share/applications/$APP_ID-uninstall.desktop"
rm -f "$HOME/.local/share/icons/hicolor/scalable/apps/$APP_ID.svg"
rm -f "$HOME/.local/bin/$APP_ID"
rm -f "$HOME/.local/bin/${APP_ID}-uninstall"
rm -f "$HOME/.local/bin/${APP_ID}-uninstall-gui"

update-desktop-database "$HOME/.local/share/applications/" 2>/dev/null || true
gtk-update-icon-cache "$HOME/.local/share/icons/hicolor" 2>/dev/null || true

echo "✓ Session Timeline désinstallé du menu système."
