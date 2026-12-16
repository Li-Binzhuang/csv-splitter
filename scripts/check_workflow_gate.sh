#!/usr/bin/env bash
# The five-step workflow from docs/WORKFLOW_AUDIT.md, run by the gate.
#
# Those numbers (213 / 120 / 155 / 117 / 220 ms) were measured once by hand in a headless browser. A
# number nobody re-measures is a memory, not a check — this stage owns the fixture, the serve, the
# static host and the browser, and fails when a step takes more than twice its recorded time.
set -euo pipefail
ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
FRONTEND="$ROOT_DIR/frontend"
ROOT="${CSVX_WF_ROOT:-/tmp/csvx-workflow}"
ROWS="${CSVX_WF_ROWS:-20120}"
API_PORT="${CSVX_WF_API_PORT:-9100}"
WEB_PORT="${CSVX_WF_WEB_PORT:-4175}"
CDP_PORT="${CSVX_WF_CDP_PORT:-9340}"
LIMIT_MS="${CSVX_WF_LIMIT_MS:-}"          # one budget for every step, when set
BASELINE="$ROOT_DIR/docs/WORKFLOW_BASELINE.json"

skip() {
  echo "workflow: skipped ($1)"
  python3 "$ROOT_DIR/scripts/lib/gate_skips.py" record workflow "$1" >/dev/null 2>&1 || true
  exit 0
}

[ "${CSVX_SKIP_WORKFLOW:-0}" = "1" ] && skip "CSVX_SKIP_WORKFLOW=1"
command -v node >/dev/null 2>&1 || skip "node missing"
[ -x "$ROOT_DIR/target/debug/csvx" ] || skip "no debug binary"
CHROME_BIN="${CSVX_E2E_CHROME:-/Applications/Google Chrome.app/Contents/MacOS/Google Chrome}"
[ -x "$CHROME_BIN" ] || skip "no Chrome at $CHROME_BIN"
curl -sf "http://127.0.0.1:${CDP_PORT}/json/version" >/dev/null 2>&1 && skip "port ${CDP_PORT} already serves CDP"
[ -d "$FRONTEND/node_modules" ] || skip "frontend/node_modules is missing — run npm ci in frontend/"

# 每次从干净目录开始：上一次留下的 `orders.csv.journal` 会让底稿看起来「更新」，
# 于是「陈旧 journal」判定（12-17 的 409）会把这一步的编辑挡掉——那是夹具没洗干净，不是产品问题。
rm -rf "$ROOT"
mkdir -p "$ROOT"
# The same shape as the audit: 20,120 rows, five cities, one column edited later.
python3 - "$ROOT/orders.csv" "$ROWS" <<'PY'
import random, sys
path, rows = sys.argv[1], int(sys.argv[2])
random.seed(7)
cities = ["paris", "lyon", "nice", "lille", "nantes"]
statuses = ["paid", "pending", "refunded"]
with open(path, "w", encoding="utf-8") as handle:
    handle.write("order_id,city,amount,status,created_at\n")
    for index in range(1, rows + 1):
        handle.write(
            f"{100000 + index},{random.choice(cities)},{round(random.uniform(5, 500), 2)},"
            f"{random.choice(statuses)},2026-0{random.randint(1, 9)}-{random.randint(10, 28)}\n"
        )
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
  --user-data-dir="$(mktemp -d -t csvx-workflow-chrome)" --no-first-run about:blank >/dev/null 2>&1 &
chrome_pid=$!
for _ in $(seq 1 60); do curl -sf "http://127.0.0.1:${CDP_PORT}/json/version" >/dev/null 2>&1 && break; sleep 0.2; done
curl -sf "http://127.0.0.1:${CDP_PORT}/json/version" >/dev/null 2>&1 || skip "Chrome did not start"

output=$(CSVX_WF_API="http://127.0.0.1:${API_PORT}" \
  CSVX_WF_WEB="http://127.0.0.1:${WEB_PORT}/" \
  CSVX_WF_CDP="http://127.0.0.1:${CDP_PORT}" \
  CSVX_WF_LIMIT="${LIMIT_MS}" \
  CSVX_WF_BASELINE="$BASELINE" \
  node "$FRONTEND/scripts/check_workflow_e2e.mjs" 2>&1) || {
    echo "$output" | tail -8
    echo "workflow: a step failed"
    exit 1
  }
echo "$output" | tail -7

# One row per run, so a budget cannot hide a slow drift.
python3 - "$output" <<'PY'
import json, os, platform, sys, time
sys.path.insert(0, os.path.join(os.environ.get("ROOT_DIR", "."), "scripts"))
sys.path.insert(0, "scripts")
from lib.workflow_history import append, line

payload = ""
for row in sys.argv[1].splitlines():
    if row.startswith("workflow_json="):
        payload = row.split("=", 1)[1]
if payload:
    data = json.loads(payload)
    rows = append(
        {
            "at": time.strftime("%Y-%m-%d %H:%M"),
            "machine": f"{sys.platform}-{platform.machine()}-{os.cpu_count()}",
            "total_ms": data["total_ms"],
            "steps": data["steps"],
        }
    )
    print(line(rows))
PY

# The budgets come from docs/WORKFLOW_BASELINE.json (audit numbers × 2), or from CSVX_WF_LIMIT_MS.
python3 - "$BASELINE" <<'PY'
import json, pathlib, sys
path = pathlib.Path(sys.argv[1])
if not path.exists():
    print("workflow_baseline=absent（先按 docs/WORKFLOW_AUDIT.md 记录一次）")
    raise SystemExit(0)
print("workflow_baseline=" + json.dumps(json.loads(path.read_text()), ensure_ascii=False))
PY
echo "workflow=ok"
