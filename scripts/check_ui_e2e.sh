#!/usr/bin/env bash
# Browser-level acceptance for the frontend, inside the gate.
#
# The pure suites cover the logic and the E2E scripts cover the real UI, but nothing in the
# gate ever opened a page: a broken bundle could pass every Rust test and every node test.
# This starts the stack, runs the notice E2E against it, and always tears the stack down.
#
#   bash scripts/check_ui_e2e.sh                    # build if needed, start, test, stop
#   CSVX_SKIP_UI_E2E=1 bash scripts/check_ui_e2e.sh # skip loudly (no Chrome, offline…)
set -euo pipefail
ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
FRONTEND="$ROOT_DIR/frontend"
API="http://127.0.0.1:8808"

# A skip is recorded, not just printed: a suite that always skips is a suite that covers
# nothing, and the log scrolls away.
skip() {
  echo "ui-e2e: skipped ($1)"
  python3 "$ROOT_DIR/scripts/lib/gate_skips.py" record ui-e2e "$1" >/dev/null 2>&1 || true
  exit 0
}

if [ "${CSVX_SKIP_UI_E2E:-0}" = "1" ]; then
  skip "CSVX_SKIP_UI_E2E=1"
fi

# Every parameter api.ts sends must be one /spec says the route accepts. A typo here removes a
# feature rather than degrading it (`col` sent as `column` made 单元格详情 answer "column not
# found"), and only a live server knows the answer, so it runs here beside the browser check.
check_params() {
  node "$FRONTEND/scripts/check_params.mjs" "$API"
  # The volume count is computed twice (browser partCount, server /export parts). If they drift
  # the browser offers a volume the server refuses; this asks the live server about the same
  # boundaries the function decides, including the exact-division case.
  # Rows come from /meta, so the same check works on the e2e sheet whatever it holds.
  node "$FRONTEND/scripts/check_parts_parity.mjs" "$API" "${CSVX_E2E_SHEET:-t.csv}" auto 2
}

if ! command -v node >/dev/null 2>&1 || ! command -v python3 >/dev/null 2>&1; then
  skip "node or python3 missing"
fi

cleanup() {
  ( cd "$FRONTEND" && node scripts/e2e_stack.mjs down >/dev/null 2>&1 ) || true
}
trap cleanup EXIT

cd "$FRONTEND"
# A machine without the frontend's dev dependencies cannot build the bundle, and the failure that
# produced was `sh: tsc: command not found` inside a stage named ui-e2e — which reads like a broken
# test rather than a missing install. Say what is missing and record the skip.
if [ ! -d node_modules ]; then
  skip "frontend/node_modules is missing — run npm ci in frontend/ to cover the browser stage"
fi

# The bundle under test must be the code in the tree.
if ! node -e '
  const { distFreshness } = await import("./scripts/lib/preflight.mjs");
  const base = new URL("./", "file://" + process.cwd() + "/").pathname.replace(/\/$/, "");
  process.exit((await distFreshness(base)) ? 1 : 0);
' >/dev/null 2>&1; then
  echo "ui-e2e: bundle is stale; building"
  npm run build --silent >/dev/null
fi

node scripts/e2e_stack.mjs up >/dev/null
check_params
CSVX_NOTICE_API="$API" npm run test:notice --silent | tail -2
# The pivot chart script is a second view of the same stack. It sat unwired for two rounds while a dialog rename broke it;
# scripts/check_e2e_wiring.py now fails when a new E2E script is neither wired nor explained.
# The sheet is the stack's own fixture (t.csv), not the orders.csv these scripts default to. Passing the wrong name made
# the script wait for a grid that never came — an unsettled top-level await with no message, which reads like a hang.
CSVX_PC_SHEET="${CSVX_E2E_SHEET:-t.csv}" \
  CSVX_PC_FRONTEND="http://127.0.0.1:${CSVX_E2E_WEB_PORT:-4173}/" CSVX_PC_API="$API" \
  timeout 180 node scripts/check_pivotchart_e2e.mjs | tail -2
# Three more scripts the audit of 区 O32 found were only "exempt" on paper: each runs green against this same stack.
CSVX_TABS_API="$API" CSVX_TABS_FRONTEND="http://127.0.0.1:${CSVX_E2E_WEB_PORT:-4173}/" \
  node scripts/check_tabs_e2e.mjs | tail -2
CSVX_PALETTE_API="$API" CSVX_PALETTE_FRONTEND="http://127.0.0.1:${CSVX_E2E_WEB_PORT:-4173}/" \
  node scripts/check_palette_e2e.mjs | tail -2
CSVX_FOCUS_API="$API" CSVX_FOCUS_FRONTEND="http://127.0.0.1:${CSVX_E2E_WEB_PORT:-4173}/" \
  node scripts/check_focus_e2e.mjs > /tmp/csvx-focus-e2e.log 2>&1 || {
    # tail -2 hides which check failed; when this stage goes red, the failing line has to be in the log.
    grep -E '^FAIL' /tmp/csvx-focus-e2e.log | head -5
    tail -2 /tmp/csvx-focus-e2e.log
    exit 1
  }
tail -1 /tmp/csvx-focus-e2e.log
echo "ui-e2e: ok"
