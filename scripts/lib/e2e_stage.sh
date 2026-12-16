#!/usr/bin/env bash
# Run one browser E2E inside a gate stage and make a failure readable.
#
# `node some_e2e.mjs | tail -2` shows the last two lines of a run. When a script with
# 27 assertions fails, those two lines are the summary and the shell's own exit path —
# the failing label, the one thing that says what broke, has scrolled out of reach.
# Sourced by scripts/check_ui_e2e.sh; scripts/test_e2e_stage.sh proves the behaviour.

# run_checked_e2e <name> <log> <command...>
#
# Success prints the script's own last line and stays quiet. Failure prints every `FAIL`
# line (capped, because a red run is a debugging session, not a transcript), then the
# last three lines so the summary is still there.
#
# The failure marker is a check line that STARTS with `FAIL` (column 1). A survey on
# 2026-12-10 found all 27 frontend/scripts/check_*_e2e.mjs printing through one
# `${ok ? "PASS" : "FAIL"}` template and no `✗`-style private marker, so `^FAIL` is exactly
# as wide as the scripts it wraps. Anything that dies without a FAIL line (a throw, an exit
# before the first assertion) goes to the crash branch below instead of disappearing, and
# the pinned sample for a non-FAIL marker lives in scripts/test_e2e_stage.sh.
# `timeout` is GNU coreutils: macOS ships without it (`env: timeout: No such file or directory` took the pivotchart stage down on the
# macOS runner while it passed locally). Prefer the tool, fall back to plain execution rather than to a missing binary.
with_timeout() {
  if command -v timeout >/dev/null 2>&1; then
    timeout "$@"
  elif command -v gtimeout >/dev/null 2>&1; then
    gtimeout "$@"
  else
    shift
    "$@"
  fi
}

run_checked_e2e() {
  local name="$1" log="$2"
  shift 2
  # Time each script: the stage is 75s and the budget has 17s of headroom, so "which script eats the time" has to be
  # answerable from the log instead of guessed.
  local started ended
  started=$(date +%s)
  if "$@" >"$log" 2>&1; then
    ended=$(date +%s)
    echo "  ${name}: $((ended - started))s"
    tail -1 "$log"
    return 0
  fi
  echo "ui-e2e: ${name} failed" >&2
  local fail_lines
  fail_lines="$(grep -E '^FAIL' "$log" | head -10 || true)"
  if [ -n "$fail_lines" ]; then
    printf '%s\n' "$fail_lines" >&2
  else
    # A script that dies before asserting (unsettled await, bad fixture) has no FAIL line.
    # Print the thrown Error block itself: a waitFor timeout now says what it awaited and
    # what was on screen, and burying that in the log is what forced a re-run to judge it.
    local error_block
    error_block="$(awk '/^Error: /{flag=1} flag' "$log" | head -8 || true)"
    if [ -n "$error_block" ]; then
      printf '%s\n' "$error_block" >&2
    else
      echo "  (no FAIL line: the script stopped before its first failed check)" >&2
    fi
  fi
  if [ -z "${error_block:-}" ]; then tail -3 "$log" >&2; fi
  return 1
}
