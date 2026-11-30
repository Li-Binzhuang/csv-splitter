#!/usr/bin/env bash
# Frontend <-> backend smoke: start `csvx serve`, run the API-contract tests,
# then stop the server. The frontend build itself is checked by `npm run build`.
set -euo pipefail
ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
FRONTEND="$ROOT_DIR/frontend"
export PATH="$HOME/.cargo/bin:$PATH"

work="$(mktemp -d)"
trap 'kill "${server_pid:-}" 2>/dev/null || true; rm -rf "$work"' EXIT

cat > "$work/smoke.csv" <<'CSV'
name,city,amount
alpha,berlin,12
beta,paris,34
gamma,lisbon,56
CSV
# Pad with rows so a deep-offset window (start=5000) has a real file to seek past.
python3 - "$work/smoke.csv" <<'PY'
import sys
path = sys.argv[1]
with open(path, "a", encoding="utf-8") as handle:
    cities = ["berlin", "paris", "lisbon", "madrid"]
    for i in range(6000):
        handle.write(f"row{i},{cities[i % len(cities)]},{i}\n")
PY

# A second, larger sheet for the M2/M3 performance evidence: window paging at
# deep offsets must not scan the whole file.
python3 -c 'import sys; f=open(sys.argv[1],"w",encoding="utf-8"); f.write("id,name,amount,region\n"); [f.write(f"{i},name{i},{i%1000},{["north","south","east","west"][i%4]}\n") for i in range(120000)]; f.close()' "$work/big.csv"

# M5 needs a real workbook on the served tree: export one with the CLI before start.
"$ROOT_DIR/target/debug/csvx" convert "$work/smoke.csv" --format xlsx --out "$work/book.xlsx" >/dev/null

port="${CSVX_SMOKE_PORT:-18765}"
cargo build -q -p csvx-cli --bin csvx
"$ROOT_DIR/target/debug/csvx" serve --root "$work" --port "$port" >"$work/serve.log" 2>&1 &
server_pid=$!

for _ in $(seq 1 100); do
  if curl -sf "http://127.0.0.1:$port/health" >/dev/null 2>&1; then break; fi
  sleep 0.1
done
curl -sf "http://127.0.0.1:$port/health" >/dev/null || { cat "$work/serve.log"; exit 1; }

CSVX_API="http://127.0.0.1:$port" CSVX_ROOT="$work" CSVX_FILE="smoke.csv" \
  CSVX_BIG_FILE="big.csv" node --test "$FRONTEND/tests/api.test.mjs"

# The frontend applies an edit, then the CLI reads the same cell: one journal,
# two clients. This is the "undo/redo consistent with CLI" half of the acceptance.
curl -sf -X POST \
  "http://127.0.0.1:$port/edit?path=smoke.csv&action=transaction&ops=set:1:name:cli-sees-me" >/dev/null
cell="$("$ROOT_DIR/target/debug/csvx" view "$work/smoke.csv" --json --start 0 --count 1 \
  | python3 -c 'import json,sys; print(json.load(sys.stdin)["rows"][0][0])')"
if [ "$cell" != "cli-sees-me" ]; then
  echo "CLI did not see the HTTP edit: got '$cell'" >&2
  exit 1
fi
curl -sf -X POST "http://127.0.0.1:$port/edit?path=smoke.csv&action=undo" >/dev/null
echo "== frontend smoke ok: CLI read the HTTP-applied cell =="
