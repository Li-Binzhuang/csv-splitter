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
# shellcheck source=scripts/lib/e2e_stage.sh
. "$ROOT_DIR/scripts/lib/e2e_stage.sh"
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
E2E_LOG_DIR="${CSVX_E2E_LOG_DIR:-${TMPDIR:-/tmp}}"
check_params
run_checked_e2e notice-only "$E2E_LOG_DIR/csvx-notice-e2e.log" \
  env CSVX_NOTICE_API="$API" npm run test:notice --silent
# The pivot chart script is a second view of the same stack. It sat unwired for two rounds while a dialog rename broke it;
# scripts/check_e2e_wiring.py now fails when a new E2E script is neither wired nor explained.
# The sheet is the stack's own fixture (t.csv), not the orders.csv these scripts default to. Passing the wrong name made
# the script wait for a grid that never came — an unsettled top-level await with no message, which reads like a hang.
run_checked_e2e pivotchart "$E2E_LOG_DIR/csvx-pivotchart-e2e.log" \
  with_timeout 180 env CSVX_PC_SHEET="${CSVX_E2E_SHEET:-t.csv}" \
  CSVX_PC_FRONTEND="http://127.0.0.1:${CSVX_E2E_WEB_PORT:-4173}/" CSVX_PC_API="$API" \
  node scripts/check_pivotchart_e2e.mjs
# Three more scripts the audit of 区 O32 found were only "exempt" on paper: each runs green against this same stack.
# A failure has to name the check that broke, so every script below goes through run_checked_e2e
# (scripts/lib/e2e_stage.sh):
# `tail -2` used to keep the summary and lose the failing label.
run_checked_e2e tabs-only "$E2E_LOG_DIR/csvx-tabs-e2e.log" \
  env CSVX_TABS_API="$API" CSVX_TABS_FRONTEND="http://127.0.0.1:${CSVX_E2E_WEB_PORT:-4173}/" \
  node scripts/check_tabs_e2e.mjs
run_checked_e2e palette-only "$E2E_LOG_DIR/csvx-palette-e2e.log" \
  env CSVX_PALETTE_API="$API" CSVX_PALETTE_FRONTEND="http://127.0.0.1:${CSVX_E2E_WEB_PORT:-4173}/" \
  node scripts/check_palette_e2e.mjs
run_checked_e2e exportcolumns "$E2E_LOG_DIR/csvx-exportcolumns-e2e.log" \
  env CSVX_EC_API="$API" CSVX_EC_FRONTEND="http://127.0.0.1:${CSVX_E2E_WEB_PORT:-4173}/" \
  node scripts/check_exportcolumns_e2e.mjs
# Range filter: the script reads its bounds from the dialog instead of hardcoding 1000/5000, which a 10–30 column
# silently clamped to 30.
run_checked_e2e range "$E2E_LOG_DIR/csvx-range-e2e.log" \
  env CSVX_RANGE_SHEET="${CSVX_E2E_SHEET:-t.csv}" CSVX_RANGE_API="$API" \
  CSVX_RANGE_FRONTEND="http://127.0.0.1:${CSVX_E2E_WEB_PORT:-4173}/" \
  node scripts/check_range_e2e.mjs
# Names compares the tab path, not the whole label (the label carries 「· 已改 N」).
# The first-run strip: three buttons a new user meets first. One of them was a silent no-op for two rounds, so they are clicked
# here on every gate run instead of once by hand.
run_checked_e2e first-run "$E2E_LOG_DIR/csvx-firstrun-e2e.log" \
  env CSVX_FR_SHEET="${CSVX_E2E_SHEET:-t.csv}" CSVX_FR_API="$API" \
  CSVX_FR_FRONTEND="http://127.0.0.1:${CSVX_E2E_WEB_PORT:-4173}/" \
  node scripts/check_firstrun_e2e.mjs
run_checked_e2e names "$E2E_LOG_DIR/csvx-names-e2e.log" \
  env CSVX_NAMES_API="$API" CSVX_NAMES_FRONTEND="http://127.0.0.1:${CSVX_E2E_WEB_PORT:-4173}/" \
  node scripts/check_names_e2e.mjs
# Freeze asks /meta how many columns the sheet has: freezing more columns than exist is clamped to 0, which read as a bug.
run_checked_e2e freeze "$E2E_LOG_DIR/csvx-freeze-e2e.log" \
  env CSVX_FREEZE_API="$API" CSVX_FREEZE_FRONTEND="http://127.0.0.1:${CSVX_E2E_WEB_PORT:-4173}/" \
  node scripts/check_freeze_e2e.mjs
run_checked_e2e values "$E2E_LOG_DIR/csvx-values-e2e.log" \
  env CSVX_VALUES_SHEET="${CSVX_E2E_SHEET:-t.csv}" CSVX_VALUES_API="$API" \
  CSVX_VALUES_FRONTEND="http://127.0.0.1:${CSVX_E2E_WEB_PORT:-4173}/" \
  node scripts/check_values_e2e.mjs
run_checked_e2e focus "$E2E_LOG_DIR/csvx-focus-e2e.log" \
  with_timeout 180 env CSVX_FOCUS_API="$API" CSVX_FOCUS_FRONTEND="http://127.0.0.1:${CSVX_E2E_WEB_PORT:-4173}/" \
  node scripts/check_focus_e2e.mjs
# A4: the focus probe must not interrupt a live cell draft. The script edits a cell, changes
# the sheet elsewhere, and reads the input afterwards; it also records that a base-file rewrite
# alone raises no banner because the stamp is journal-only.
run_checked_e2e draftfocus "$E2E_LOG_DIR/csvx-draftfocus-e2e.log" \
  with_timeout 180 env CSVX_DRAFT_API="$API" CSVX_DRAFT_FRONTEND="http://127.0.0.1:${CSVX_E2E_WEB_PORT:-4173}/" \
  CSVX_DRAFT_FILE="${CSVX_E2E_ROOT:-/tmp/csvx-fl}/t.csv" \
  node scripts/check_draftfocus_e2e.mjs
# Column rename / drop live in the header; both write the journal, and undo must bring the
# column back with its data. UI_REACH item 9 used to say drop/rename had no entry.
run_checked_e2e columns "$E2E_LOG_DIR/csvx-columns-e2e.log" \
  with_timeout 180 env CSVX_COL_API="$API" CSVX_COL_FRONTEND="http://127.0.0.1:${CSVX_E2E_WEB_PORT:-4173}/" \
  node scripts/check_columns_e2e.mjs
# 「按块数拆分」: real /split job from three fields, then the existing-archive refusal and
# the inline replace. The CLI merge round-trip is asserted by the shell lines below.
run_checked_e2e splitblocks "$E2E_LOG_DIR/csvx-splitblocks-e2e.log" \
  with_timeout 240 env CSVX_SB_SHEET="${CSVX_E2E_SHEET:-t.csv}" CSVX_SB_API="$API" \
  CSVX_SB_FRONTEND="http://127.0.0.1:${CSVX_E2E_WEB_PORT:-4173}/" \
  node scripts/check_splitblocks_e2e.mjs
# A sheet big enough for a real far jump: the sparse index is built by the first page read,
# and this proves neither a 100-row nor a 15,000-row jump ever asks /index explicitly.
AUTOINDEX_SHEET="${CSVX_E2E_AUTOINDEX_SHEET:-autoindex.csv}"
if [ ! -f "${CSVX_E2E_ROOT:-/tmp/csvx-fl}/$AUTOINDEX_SHEET" ]; then
  python3 - "${CSVX_E2E_ROOT:-/tmp/csvx-fl}/$AUTOINDEX_SHEET" <<'PY'
import sys
with open(sys.argv[1], "w") as f:
    f.write("id,city,amount\n")
    for i in range(20_000):
        f.write(f"{i},C{i % 50},{i % 1000}\n")
PY
fi
run_checked_e2e autoindex "$E2E_LOG_DIR/csvx-autoindex-e2e.log" \
  with_timeout 240 env CSVX_AI_SHEET="$AUTOINDEX_SHEET" CSVX_AI_API="$API" \
  CSVX_AI_FRONTEND="http://127.0.0.1:${CSVX_E2E_WEB_PORT:-4173}/" \
  node scripts/check_autoindex_e2e.mjs

# Opt-in 「导出后校验」: unchecked changes nothing; checked runs the real split→merge→cmp.
run_checked_e2e exportverify "$E2E_LOG_DIR/csvx-exportverify-e2e.log" \
  with_timeout 240 env CSVX_EV_SHEET="${CSVX_E2E_SHEET:-t.csv}" CSVX_EV_API="$API" \
  CSVX_EV_FRONTEND="http://127.0.0.1:${CSVX_E2E_WEB_PORT:-4173}/" \
  node scripts/check_exportverify_e2e.mjs
# The archive the UI produced must come back through the CLI, byte for byte.
SPLIT_ROOT="${CSVX_E2E_ROOT:-/tmp/csvx-fl}"
if [ -f "$SPLIT_ROOT/${CSVX_E2E_SHEET:-t.csv}" ]; then
  STEM="$(basename "${CSVX_E2E_SHEET:-t.csv}" | sed 's/\.[^.]*$//')"
  if [ -f "$SPLIT_ROOT/${STEM}-split.tar" ]; then
    # The dialog's own merge output is the artifact under test; fall back to a CLI merge only
    # when the browser phase could not leave one behind.
    MERGED="$SPLIT_ROOT/${STEM}-split-merged.csv"
    if [ ! -f "$MERGED" ]; then
      "$ROOT_DIR/target/debug/csvx" merge "$SPLIT_ROOT/${STEM}-split.tar" -o "$MERGED" >/dev/null 2>&1
    fi
    cmp "$SPLIT_ROOT/${CSVX_E2E_SHEET:-t.csv}" "$MERGED" >/dev/null 2>&1 \
      || { echo "ui-e2e: the archive did not round-trip byte for byte"; exit 1; }
  fi
fi
echo "ui-e2e: ok"
