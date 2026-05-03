#!/usr/bin/env bash
# launch.sh — Lance Session Timeline. Compile si besoin.
set -euo pipefail
DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN="$DIR/target/release/session-timeline"
if [ ! -f "$BIN" ]; then
  echo "Compilation initiale (peut prendre quelques minutes)…"
  cd "$DIR" && cargo build --release
fi
exec "$BIN" "$@"
