#!/usr/bin/env bash
# Prove scripts/lib/e2e_stage.sh: a failing E2E says which check failed.
set -euo pipefail
ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck source=scripts/lib/e2e_stage.sh
. "$ROOT_DIR/scripts/lib/e2e_stage.sh"
TMP="$(mktemp -d -t csvx-e2e-stage)"
trap 'rm -rf "$TMP"' EXIT
failures=0
ok() { printf 'PASS %s\n' "$1"; }
bad() { printf 'FAIL %s\n' "$1"; failures=$((failures + 1)); }

# 1. Success: a timing line then the script's own last line. The timing is the whole point
#    of the per-script numbers (`75s` lives in these scripts, not in startup), so the contract
#    is "quiet except for the duration and the summary", not "summary only".
success_out="$(run_checked_e2e quiet "$TMP/quiet.log" bash -c 'echo "check one"; echo "12/12 passed"')"
case "$success_out" in
  "  quiet: "*"s"*"12/12 passed") ok "success prints the duration then the summary" ;;
  *) bad "success printed: ${success_out}" ;;
esac

# 2. Failure: every FAIL line is there, plus the tail, and the return code is 1.
set +e
failure_out="$(run_checked_e2e broken "$TMP/broken.log" bash -c '
echo "grid loaded"
echo "FAIL the newest file becomes the active tab"
echo "FAIL the tablist has role=tablist"
echo "3/5 passed"
exit 1' 2>&1)"
rc=$?
set -e
[ "$rc" -eq 1 ] && ok "failure returns 1" || bad "failure returned ${rc}"
case "$failure_out" in
  *"FAIL the newest file becomes the active tab"*) ok "the failing label is printed" ;;
  *) bad "missing the failing label: ${failure_out}" ;;
esac
case "$failure_out" in
  *"5 passed"*) ok "the summary is kept" ;;
  *) bad "missing the summary: ${failure_out}" ;;
esac
case "$failure_out" in
  *"ui-e2e: broken failed"*) ok "the stage names the script that broke" ;;
  *) bad "the failure is anonymous: ${failure_out}" ;;
esac

# 3. A script that dies before asserting: no FAIL line, and the test says so instead of
#    printing an empty section that reads like "nothing failed".
set +e
crash_out="$(run_checked_e2e crashed "$TMP/crash.log" bash -c 'echo "startup"; exit 2' 2>&1)"
set -e
case "$crash_out" in
  *"no FAIL line"*) ok "a crash is labelled as one" ;;
  *) bad "a crash looked like a quiet failure: ${crash_out}" ;;
esac

# 4. The gate stage actually uses it. A helper nobody calls is a helper that proves nothing.
grep -q 'scripts/lib/e2e_stage.sh' "$ROOT_DIR/scripts/check_ui_e2e.sh" \
  && ok "the ui-e2e stage sources the helper" || bad "the ui-e2e stage does not source the helper"
calls="$(grep -c '^run_checked_e2e ' "$ROOT_DIR/scripts/check_ui_e2e.sh" || true)"
wired=0
# `notice` runs through the npm script (frontend/package.json: test:notice), which is why it is
# matched by that name and not by its file.
for marker in scripts/check_tabs_e2e.mjs scripts/check_palette_e2e.mjs scripts/check_focus_e2e.mjs \
  scripts/check_pivotchart_e2e.mjs test:notice; do
  grep -q "${marker}" "$ROOT_DIR/scripts/check_ui_e2e.sh" && wired=$((wired + 1))
done
[ "$calls" -ge 5 ] && [ "$wired" -eq 5 ] && ok "every wired script goes through the helper (${calls} calls, ${wired}/5 scripts)" \
  || bad "helper calls=${calls}, scripts present=${wired}/5"
grep -qE '\| tail -2' "$ROOT_DIR/scripts/check_ui_e2e.sh" \
  && bad "a failure is still piped through tail -2" || ok "no failing run is piped through tail -2"
# 5. The marker contract: a check failure is a line starting with `FAIL`. A script that
#    invents its own marker (✗, "failed") is not recognised as a check failure — the crash
#    branch says so and the tail still shows the line, so the gap is stated instead of
#    hidden. This sample is the fixed example: change the helper's regex and it turns red.
set +e
odd_out="$(run_checked_e2e odd "$TMP/odd.log" bash -c 'echo "✗ the tab did not open"; echo "0/2 passed"; exit 1' 2>&1)"
set -e
case "$odd_out" in
  *"no FAIL line"*) ok "a non-FAIL marker lands in the crash branch" ;;
  *) bad "a non-FAIL marker was treated as a check failure: ${odd_out}" ;;
esac
case "$odd_out" in
  *"✗ the tab did not open"*) ok "the non-FAIL line is still shown through the tail" ;;
  *) bad "the non-FAIL line vanished: ${odd_out}" ;;
esac

# 6. Survey: the helper's `^FAIL` must be no narrower than the scripts it wraps.
scripts_dir="$ROOT_DIR/frontend/scripts"
all_e2e="$(ls "$scripts_dir"/check_*_e2e.mjs 2>/dev/null | wc -l | tr -d ' ')"
speaking="$(grep -l '"FAIL"' "$scripts_dir"/check_*_e2e.mjs 2>/dev/null | wc -l | tr -d ' ')"
exotic="$(grep -lE '✗|✘|✖|❌' "$scripts_dir"/check_*_e2e.mjs 2>/dev/null | wc -l | tr -d ' ' || true)"
[ "$all_e2e" -ge 20 ] && [ "$speaking" -eq "$all_e2e" ] && [ "$exotic" -eq 0 ] \
  && ok "all ${all_e2e} check scripts emit line-start FAIL, none uses a private marker" \
  || bad "check scripts=${all_e2e}, speaking FAIL=${speaking}, exotic markers=${exotic}"

printf 'e2e_stage_self_test_failures=%s\n' "$failures"
[ "$failures" -eq 0 ]
