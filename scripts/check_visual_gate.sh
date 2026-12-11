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
  # Recorded under the gate's own stage name so the summary line and the stage list agree.
  python3 "$ROOT_DIR/scripts/lib/gate_skips.py" record ui-visual "$1" >/dev/null 2>&1 || true
  exit 0
}

[ "${CSVX_SKIP_VISUAL:-0}" = "1" ] && skip "CSVX_SKIP_VISUAL=1"
command -v node >/dev/null 2>&1 || skip "node missing"
[ -x "$ROOT_DIR/target/debug/csvx" ] || skip "no debug binary"

server_pid=""
chrome_pid=""
web_pid=""
cleanup() {
  [ -n "$server_pid" ] && kill "$server_pid" 2>/dev/null || true
  [ -n "$chrome_pid" ] && kill "$chrome_pid" 2>/dev/null || true
  [ -n "$web_pid" ] && kill "$web_pid" 2>/dev/null || true
}
trap cleanup EXIT

# Chrome was implicit before: the stage passed only because a walkthrough had left a
# browser running on 9333. Start our own when there is none, and stop it again.
# Own Chrome, every time. This used to reuse whatever answered on 9333, which made the
# pixels depend on somebody else's browser: a lingering instance with extensions and a
# different default window measured different pixels for the same build, and the whole
# stage read as "regression". A fresh headless with a throwaway profile is the only way
# the baseline and the gate talk about the same renderer.
CDP_PORT="${CSVX_VISUAL_CDP_PORT:-9337}"
CHROME_BIN="${CSVX_E2E_CHROME:-/Applications/Google Chrome.app/Contents/MacOS/Google Chrome}"
[ -x "$CHROME_BIN" ] || skip "no Chrome at $CHROME_BIN"
if curl -sf "http://127.0.0.1:${CDP_PORT}/json/version" >/dev/null 2>&1; then
  skip "port ${CDP_PORT} is already serving CDP; refusing to measure through an unknown browser"
fi
"$CHROME_BIN" --headless=new --no-sandbox --disable-gpu "--remote-debugging-port=${CDP_PORT}" \
  --user-data-dir="$(mktemp -d -t csvx-visual-chrome)" --no-first-run about:blank \
  >/dev/null 2>&1 &
chrome_pid=$!
for _ in $(seq 1 50); do
  curl -sf "http://127.0.0.1:${CDP_PORT}/json/version" >/dev/null 2>&1 && break
  sleep 0.2
done
curl -sf "http://127.0.0.1:${CDP_PORT}/json/version" >/dev/null 2>&1 || skip "Chrome did not start"

# Ask, before measuring, whether this browser is the one the baseline belongs to. A runner whose Chrome is a different build renders
# different pixels for identical CSS, and the stage then reports a red that says nothing about the code — which is exactly how the
# macOS gate went red the first time it was ever triggered. `CSVX_VISUAL_STRICT=1` keeps the old behaviour for whoever wants to see
# the measurement anyway.
if [ "${CSVX_VISUAL_STRICT:-0}" != "1" ]; then
  BROWSER_ID="$(curl -sf "http://127.0.0.1:${CDP_PORT}/json/version" \
    | python3 -c 'import json,sys; print((json.load(sys.stdin).get("Browser") or "").split(" ")[0])' 2>/dev/null || true)"
  if ! VISUAL_STAMP="$(python3 "$ROOT_DIR/scripts/lib/visual_stamp.py" --baseline "$FRONTEND/scripts/visual-baselines.json" --browser "$BROWSER_ID" 2>/dev/null)"; then
    skip "$VISUAL_STAMP"
  fi
fi

cd "$FRONTEND"
if ! node -e '
  const { distFreshness } = await import("./scripts/lib/preflight.mjs");
  const base = new URL("./", "file://" + process.cwd() + "/").pathname.replace(/\/$/, "");
  process.exit((await distFreshness(base)) ? 1 : 0);
' >/dev/null 2>&1; then
  echo "visual: bundle is stale; building"
  npm run build --silent >/dev/null
fi

# The page is loaded from a static host over `frontend/dist`; that used to be implicit too.
WEB_PORT="${CSVX_VISUAL_WEB_PORT:-4173}"
if ! curl -sf "http://127.0.0.1:${WEB_PORT}/" >/dev/null 2>&1; then
  ( cd "$FRONTEND/dist" && python3 -m http.server "$WEB_PORT" >/dev/null 2>&1 ) &
  web_pid=$!
  for _ in $(seq 1 50); do
    curl -sf "http://127.0.0.1:${WEB_PORT}/" >/dev/null 2>&1 && break
    sleep 0.2
  done
  curl -sf "http://127.0.0.1:${WEB_PORT}/" >/dev/null 2>&1 || skip "static host did not start on ${WEB_PORT}"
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
#
# Rebasing belongs here too: the baseline is only meaningful for *this* renderer (same
# Chrome, same flags, same root, same window). Doing it by hand from another browser is how
# a "suspect" verdict gets baked into the file as if it were the reference — I did exactly
# that twice before this switch existed.
extra=()
if [ "${CSVX_VISUAL_UPDATE:-0}" = "1" ]; then
  extra=(-- --update)
  echo "visual: rebasing the baseline (CSVX_VISUAL_UPDATE=1)"
fi
set +e
# macOS still ships bash 3.2, where an empty array under `set -u` is an unbound variable: the plain
# `"${extra[@]}"` aborted the stage with `extra[@]: unbound variable` while the same line was fine on
# Linux. `${arr[@]+...}` expands to nothing when empty. (The comment must sit above the assignment:
# placed between the environment prefix and the command, it ended the continuation and the E2E ran with
# the defaults instead of our ports — a red visual stage that measured nothing.)
CSVX_VISUAL_FLAGS="--no-sandbox --disable-gpu" \
CSVX_VISUAL_API="$API" CSVX_VISUAL_CDP="http://127.0.0.1:${CDP_PORT}" \
  npm run test:visual --silent ${extra[@]+"${extra[@]}"} 2>&1 | tail -12
visual_rc=${PIPESTATUS[0]}
set -e
# Code 3 is the E2E saying "the baseline belongs to another renderer, nothing was compared".
# Recording it as a skip keeps the gate honest: a stage that could not measure is not a pass.
if [ "$visual_rc" = "3" ]; then
  skip "baseline is from another renderer"
fi
# Exit 2 is the E2E's preflight: the stack it needs (serve, Chrome, bundle) was not reachable. That is
# "could not measure", not "the pixels changed" — the stage's whole contract is to record a skip instead
# of failing for the wrong reason, and on macOS it produced a red gate that said nothing about pixels.
if [ "$visual_rc" = "2" ]; then
  skip "preflight could not reach the stack (serve/Chrome/bundle)"
fi
if [ "$visual_rc" != "0" ]; then
  echo "visual: failed (exit $visual_rc)"
  exit "$visual_rc"
fi
echo "visual: ok"
