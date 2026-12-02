#!/usr/bin/env bash
# Pixel regression inside the gate.
#
# The visual check existed but only ran when somebody remembered it, against a serve that
# had to be rooted where the script expects: twice tonight that produced a misleading
# failure (wrong root → wrong table → "regression"). This stage owns its root, builds a
# stale bundle first, and records a skip instead of failing when it cannot judge.
#
#   bash scripts/check_visual_gate.sh
#   CSVX_SKIP_VISUAL=1 bash scripts/check_visual_gate.sh
set -euo pipefail
ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
FRONTEND="$ROOT_DIR/frontend"
API_PORT="${CSVX_VISUAL_API_PORT:-8811}"
API="http://127.0.0.1:${API_PORT}"
ROOT="${CSVX_VISUAL_ROOT:-/tmp/csvx-visual}"

skip() {
  echo "visual: skipped ($1)"
  python3 "$ROOT_DIR/scripts/lib/gate_skips.py" record visual "$1" >/dev/null 2>&1 || true
  exit 0
}

[ "${CSVX_SKIP_VISUAL:-0}" = "1" ] && skip "CSVX_SKIP_VISUAL=1"
command -v node >/dev/null 2>&1 || skip "node missing"
[ -x "$ROOT_DIR/target/debug/csvx" ] || skip "no debug binary"

server_pid=""
cleanup() {
  [ -n "$server_pid" ] && kill "$server_pid" 2>/dev/null || true
}
trap cleanup EXIT

cd "$FRONTEND"
if ! node -e '
  const { distFreshness } = await import("./scripts/lib/preflight.mjs");
  const base = new URL("./", "file://" + process.cwd() + "/").pathname.replace(/\/$/, "");
  process.exit((await distFreshness(base)) ? 1 : 0);
' >/dev/null 2>&1; then
  echo "visual: bundle is stale; building"
  npm run build --silent >/dev/null
fi

mkdir -p "$ROOT"
if ! curl -sf "${API}/health" >/dev/null 2>&1; then
  "$ROOT_DIR/target/debug/csvx" serve --root "$ROOT" --addr "127.0.0.1:${API_PORT}" >/dev/null 2>&1 &
  server_pid=$!
  for _ in $(seq 1 60); do
    curl -sf "${API}/health" >/dev/null 2>&1 && break
    sleep 0.2
  done
fi

# The E2E prints which build it measured; keep that line in the gate log.
CSVX_VISUAL_API="$API" npm run test:visual --silent 2>&1 | tail -4
echo "visual: ok"
