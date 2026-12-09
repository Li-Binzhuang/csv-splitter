#!/usr/bin/env bash
# Run the gate and keep its exit status, which a pipeline would eat.
#
# `bash scripts/dev.sh gate | tail` reports tail's status, not the gate's: a failing clippy
# run then looks like success to anything chained with `&&`. This wrapper captures the
# status, shows the tail, and prints it, so a caller can trust `$?`.
#
#   scripts/gate.sh            run the gate
#   GATE_FAIL_TEST=1 scripts/gate.sh   self-test: exits 3 without compiling anything
set -uo pipefail
cd "$(dirname "$0")/.."

if [ "${GATE_FAIL_TEST:-0}" = "1" ]; then
  # Run the real gate with the injected failing stage: the point is to prove the gate names
  # the stage that failed, not merely that some wrapper can exit 3.
  log=$(mktemp)
  bash scripts/dev.sh gate >"$log" 2>&1
  code=$?
  grep -E "== stage (selftest) failed ==" "$log" | head -1
  rm -f "$log"
  echo "== gate exit=$code =="
  exit "$code"
fi

log=$(mktemp)
bash scripts/dev.sh gate >"$log" 2>&1
code=$?
if [ "$code" -ne 0 ]; then
  # The stage that failed is the one line a reader needs; it used to be missing from CI logs
  # because the filter below only matched compiler/test noise and then filled its 20 lines.
  first_failed=$(grep -nE "== stage .* failed" "$log" | head -1 | cut -d: -f1)
  if [ -n "${first_failed:-}" ]; then
    # The failed stage's own output is the eight lines above its marker; a script stage
    # (volume-baseline, endpoints…) explains itself there and nowhere else.
    start=$((first_failed > 8 ? first_failed - 8 : 1))
    sed -n "${start},$((first_failed - 1))p" "$log" | sed 's/^/  | /'
  fi
  grep -E "== stage .* failed" "$log" | head -3 || true
  # Then *which test*, before the noise: the CLI's own tests print "error: ..." as expected stderr,
  # so a plain error grep fills its budget and the failing test name never appears. The macOS gate
  # failed in `tests` twice with only that noise in the log.
  grep -E "^(---- .* stdout ----|test .* FAILED|assertion .* failed)" "$log" | head -6 || true
  grep -E "^error|FAILED|panicked|Diff in" "$log" | grep -v "== stage" | head -20 || true
fi
tail -n 5 "$log"
rm -f "$log"
echo "== gate exit=$code =="
exit "$code"
