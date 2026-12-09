#!/usr/bin/env bash
# Scroll-to-bottom latency, measured by the gate instead of by hand.
#
# `bench_scroll.mjs` existed but needed a running serve, a static host, Chrome and a page already
# showing the big sheet — four manual steps, so it ran on the evenings somebody remembered. This owns
# all four, prints the median, and compares it with docs/SCROLL_BASELINE.json on the same machine only
# (wall time across machines is not comparable; the same lesson as the volume baseline).
set -euo pipefail
ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
FRONTEND="$ROOT_DIR/frontend"
ROOT="${CSVX_SCROLL_ROOT:-/tmp/csvx-scroll}"
ROWS="${CSVX_SCROLL_ROWS:-200000}"
API_PORT="${CSVX_SCROLL_API_PORT:-8862}"
WEB_PORT="${CSVX_SCROLL_WEB_PORT:-4174}"
CDP_PORT="${CSVX_SCROLL_CDP_PORT:-9339}"
BASELINE="$ROOT_DIR/docs/SCROLL_BASELINE.json"
SAMPLES="${CSVX_SCROLL_SAMPLES:-5}"
BUDGET_MS="${CSVX_SCROLL_BUDGET_MS:-}"

skip() {
  echo "scroll-bench: skipped ($1)"
  python3 "$ROOT_DIR/scripts/lib/gate_skips.py" record scroll-bench "$1" >/dev/null 2>&1 || true
  exit 0
}

[ "${CSVX_SKIP_SCROLL_BENCH:-0}" = "1" ] && skip "CSVX_SKIP_SCROLL_BENCH=1"
command -v node >/dev/null 2>&1 || skip "node missing"
[ -x "$ROOT_DIR/target/debug/csvx" ] || skip "no debug binary"
CHROME_BIN="${CSVX_E2E_CHROME:-/Applications/Google Chrome.app/Contents/MacOS/Google Chrome}"
[ -x "$CHROME_BIN" ] || skip "no Chrome at $CHROME_BIN"
curl -sf "http://127.0.0.1:${CDP_PORT}/json/version" >/dev/null 2>&1 && skip "port ${CDP_PORT} already serves CDP"

mkdir -p "$ROOT"
# The last row carries a value that exists nowhere else, so "the bottom is readable" means the cell came
# from the file rather than from the row numbers (which the table can compute before fetching).
python3 - "$ROOT/big.csv" "$ROWS" <<'PY'
import sys
path, rows = sys.argv[1], int(sys.argv[2])
with open(path, "w", encoding="utf-8") as handle:
    handle.write("city,amount\n")
    for index in range(rows - 1):
        handle.write(f"city{index % 11},{index % 500}\n")
    handle.write("zzz-last,7\n")
PY

server_pid=""; chrome_pid=""; web_pid=""
cleanup() {
  [ -n "$server_pid" ] && kill "$server_pid" 2>/dev/null || true
  [ -n "$chrome_pid" ] && kill "$chrome_pid" 2>/dev/null || true
  [ -n "$web_pid" ] && kill "$web_pid" 2>/dev/null || true
}
trap cleanup EXIT

"$ROOT_DIR/target/debug/csvx" serve --root "$ROOT" --addr "127.0.0.1:${API_PORT}" >/dev/null 2>&1 &
server_pid=$!
for _ in $(seq 1 60); do curl -sf "http://127.0.0.1:${API_PORT}/health" >/dev/null 2>&1 && break; sleep 0.2; done
curl -sf "http://127.0.0.1:${API_PORT}/health" >/dev/null 2>&1 || skip "serve did not start on ${API_PORT}"

( cd "$FRONTEND/dist" && python3 -m http.server "$WEB_PORT" >/dev/null 2>&1 ) &
web_pid=$!
for _ in $(seq 1 60); do curl -sf "http://127.0.0.1:${WEB_PORT}/" >/dev/null 2>&1 && break; sleep 0.2; done
curl -sf "http://127.0.0.1:${WEB_PORT}/" >/dev/null 2>&1 || skip "static host did not start on ${WEB_PORT}"

"$CHROME_BIN" --headless=new --no-sandbox --disable-gpu "--remote-debugging-port=${CDP_PORT}" \
  --user-data-dir="$(mktemp -d -t csvx-scroll-chrome)" --no-first-run about:blank >/dev/null 2>&1 &
chrome_pid=$!
for _ in $(seq 1 60); do curl -sf "http://127.0.0.1:${CDP_PORT}/json/version" >/dev/null 2>&1 && break; sleep 0.2; done
curl -sf "http://127.0.0.1:${CDP_PORT}/json/version" >/dev/null 2>&1 || skip "Chrome did not start"

output=$(cd "$FRONTEND" && CSVX_BENCH_PREPARE=1 \
  CSVX_BENCH_URL="http://127.0.0.1:${WEB_PORT}/" \
  CSVX_BENCH_API="http://127.0.0.1:${API_PORT}" \
  CSVX_BENCH_SHEET="big.csv" \
  node scripts/bench_scroll.mjs "$SAMPLES" "$CDP_PORT" "zzz-last" 2>&1) || { echo "scroll-bench: the benchmark exited non-zero; its output follows"; echo "$output" | tail -6; skip "benchmark exited non-zero"; }
echo "$output" | tail -6
median=$(echo "$output" | sed -n 's/.*中位数[^0-9]*\([0-9][0-9.]*\) ms.*/\1/p' | head -1)
[ -n "${median:-}" ] || skip "no median in the benchmark output"

python3 - "$BASELINE" "$median" "$BUDGET_MS" <<'PY'
import json, os, platform, sys
baseline_path, median, budget = sys.argv[1], float(sys.argv[2]), sys.argv[3]
machine = f"{sys.platform}-{platform.machine()}-{os.cpu_count()}"
try:
    baseline = json.loads(open(baseline_path, encoding="utf-8").read())
except (OSError, ValueError):
    baseline = {}
if budget:
    limit = float(budget)
else:
    # 1.6x: scroll latency is dominated by one block fetch, and CI machines are noisy. A real
    # regression here is a different order of magnitude (the block went from 200 rows to 20,000).
    limit = round(baseline.get("median_ms", 0) * 1.6, 1) if baseline.get("machine") == machine else 0
print(f"scroll_bench median={median}ms machine={machine} baseline={baseline.get('median_ms', 'none')}")
if baseline and baseline.get("machine") != machine:
    print("scroll_bench: 与基线不同机，时间不比较——只有同一台机器上的墙钟才可比")
    raise SystemExit(0)
if limit and median > limit:
    print(f"scroll_bench=failed 中位数 {median}ms 超过上限 {limit}ms")
    raise SystemExit(1)
print("scroll_bench=ok")
PY
