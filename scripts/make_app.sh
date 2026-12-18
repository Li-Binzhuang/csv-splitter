#!/usr/bin/env bash
# Build a locally double-clickable macOS app around `csvx app`.
#
# Everything here is generated: the binary and the built frontend are copied in, and the
# launcher is a four-line shell script. No signed binary is checked into the repository.
# Distribution to another machine is a separate (unsigned) problem — see docs/APP_ENTRY.md.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/dist/csvx.app"
BIN="${1:-}"

supports_app() {
  "$1" --help 2>/dev/null | grep -q '^  app '
}

if [[ -z "$BIN" ]]; then
  for candidate in "$ROOT/target/release/csvx" "$ROOT/target/debug/csvx"; do
    if [[ -x "$candidate" ]] && supports_app "$candidate"; then BIN="$candidate"; break; fi
  done
fi
if [[ ! -x "$BIN" ]]; then
  echo "error: no csvx binary supports 'app'; run: cargo build --release" >&2
  exit 1
fi
if ! supports_app "$BIN"; then
  echo "error: $BIN does not support 'app'; rebuild it first" >&2
  exit 1
fi
if [[ ! -f "$ROOT/frontend/dist/index.html" ]]; then
  echo "error: frontend/dist is missing; run: (cd frontend && npm run build)" >&2
  exit 1
fi

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS"
cp "$BIN" "$APP/Contents/MacOS/csvx"
cp -R "$ROOT/frontend/dist" "$APP/Contents/MacOS/web"

cat > "$APP/Contents/MacOS/csvx-launcher" <<'LAUNCH'
#!/bin/bash
DIR="$(cd "$(dirname "$0")" && pwd)"
exec "$DIR/csvx" app
LAUNCH
chmod +x "$APP/Contents/MacOS/csvx-launcher"

cat > "$APP/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>csvx</string>
  <key>CFBundleDisplayName</key><string>csvx</string>
  <key>CFBundleIdentifier</key><string>cn.csvx.app</string>
  <key>CFBundleExecutable</key><string>csvx-launcher</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>4.2.0</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST

echo "built $APP"
echo "double-click it in Finder; the first screen is the system folder chooser."
