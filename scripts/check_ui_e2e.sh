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

if [ "${CSVX_SKIP_UI_E2E:-0}" = "1" ]; then
  echo "ui-e2e: skipped (CSVX_SKIP_UI_E2E=1)"
  exit 0
fi

if ! command -v node >/dev/null 2>&1 || ! command -v python3 >/dev/null 2>&1; then
  echo "ui-e2e: skipped (node or python3 missing)"
  exit 0
fi

cleanup() {
  ( cd "$FRONTEND" && node scripts/e2e_stack.mjs down >/dev/null 2>&1 ) || true
}
trap cleanup EXIT

# The bundle under test must be the code in the tree.
cd "$FRONTEND"
if ! node -e '
  const { distFreshness } = await import("./scripts/lib/preflight.mjs");
  const base = new URL("./", "file://" + process.cwd() + "/").pathname.replace(/\/$/, "");
  process.exit((await distFreshness(base)) ? 1 : 0);
' >/dev/null 2>&1; then
  echo "ui-e2e: bundle is stale; building"
  npm run build --silent >/dev/null
fi

node scripts/e2e_stack.mjs up >/dev/null
CSVX_NOTICE_API="$API" npm run test:notice --silent | tail -2
echo "ui-e2e: ok"
