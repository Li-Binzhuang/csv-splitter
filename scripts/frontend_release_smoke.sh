#!/usr/bin/env bash
# M12 release smoke: build the standalone bundle, verify it, then serve it as a
# static directory and fetch the entry + assets over HTTP.
set -euo pipefail
ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
FRONTEND="$ROOT_DIR/frontend"

cd "$FRONTEND"
npm run release

port="${CSVX_FRONTEND_PORT:-18790}"
python3 -m http.server --directory "$FRONTEND/dist" "$port" >/dev/null 2>&1 &
server_pid=$!
trap 'kill "$server_pid" 2>/dev/null || true' EXIT
for _ in $(seq 1 100); do
  curl -sf "http://127.0.0.1:$port/" >/dev/null 2>&1 && break
  sleep 0.1
done

html="$(curl -sf "http://127.0.0.1:$port/")"
[[ "$html" == *'id="root"'* ]] || { echo "index.html lost #root" >&2; exit 1; }
asset="$(printf '%s' "$html" | grep -o '/assets/[A-Za-z0-9._-]*\.js' | head -1)"
[[ -n "$asset" ]] || { echo "index.html references no js asset" >&2; exit 1; }
size="$(curl -sf "http://127.0.0.1:$port$asset" | wc -c | tr -d ' ')"
[[ "$size" -gt 1024 ]] || { echo "asset too small: $size bytes" >&2; exit 1; }
echo "== frontend release smoke ok: index + $asset ($size bytes) =="
