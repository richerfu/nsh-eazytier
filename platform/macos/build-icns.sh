#!/usr/bin/env bash
# Builds AppIcon.icns from the Apple HIG 824x824-in-1024x1024 continuous-squircle
# RGBA master (`assets/icon/icon-macos.png`) so macOS Dock & Finder render smooth
# transparent-corner superellipse geometry instead of a stiff 90-degree square.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SRC_PNG="${1:-$ROOT_DIR/assets/icon/icon-macos.png}"
OUT_ICNS="${2:-$ROOT_DIR/target/AppIcon.icns}"

if [[ ! -f "$SRC_PNG" ]]; then
  echo "error: master icon not found at $SRC_PNG" >&2
  exit 1
fi

WORK_DIR="$(mktemp -d)"
ICONSET_DIR="$WORK_DIR/AppIcon.iconset"
mkdir -p "$ICONSET_DIR" "$(dirname "$OUT_ICNS")"
trap 'rm -rf "$WORK_DIR"' EXIT

for sz in 16 32 128 256 512; do
  sz2=$((sz * 2))
  sips -z "$sz"  "$sz"  "$SRC_PNG" --out "$ICONSET_DIR/icon_${sz}x${sz}.png" >/dev/null
  sips -z "$sz2" "$sz2" "$SRC_PNG" --out "$ICONSET_DIR/icon_${sz}x${sz}@2x.png" >/dev/null
done

iconutil -c icns "$ICONSET_DIR" -o "$OUT_ICNS"
echo "Built $OUT_ICNS from $SRC_PNG"
