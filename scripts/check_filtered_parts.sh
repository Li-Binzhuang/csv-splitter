#!/usr/bin/env bash
# Can a filtered result be exported in parts? The interface says "最多 10 万行", which reads like the
# answer is no; the service says yes for per-volume downloads and no for the ZIP pack. This checks both,
# because a copy that disagrees with the endpoint is worse than no copy.
#
# 300,000 rows, one third of them paris, so a filter leaves 100,000 — more than one volume.
set -euo pipefail
ROOT=$(mktemp -d)
trap 'kill "${SERVER_PID:-0}" 2>/dev/null || true; rm -rf "$ROOT"' EXIT
PORT=${CSVX_FP_PORT:-8781}
ROWS=${CSVX_FP_ROWS:-300000}

python3 - "$ROOT/f.csv" "$ROWS" <<'PY'
import sys
path, rows = sys.argv[1], int(sys.argv[2])
with open(path, "w", encoding="utf-8") as handle:
    handle.write("city,amount\n")
    for index in range(rows):
        handle.write(("paris" if index % 3 == 0 else "lyon") + f",{index % 100}\n")
PY

"${CSVX_BIN:-./target/debug/csvx}" serve --root "$ROOT" --addr "127.0.0.1:$PORT" >/dev/null 2>&1 &
SERVER_PID=$!
for _ in $(seq 1 60); do
  if curl -s -o /dev/null "http://127.0.0.1:$PORT/meta?path=f.csv"; then break; fi
  sleep 0.2
done

part_url="http://127.0.0.1:$PORT/export?path=f.csv&format=csv&where=city%3Dparis&limit=50000&start=0"
code=$(curl -s -o "$ROOT/part.csv" -w '%{http_code}' "$part_url")
lines=$(wc -l < "$ROOT/part.csv" | tr -d ' ')
first=$(sed -n '2p' "$ROOT/part.csv")
echo "filtered part: code=$code lines=$lines first=$first"
[ "$code" = "200" ] || { echo "filtered part was refused ($code)"; exit 1; }
[ "$lines" = "50001" ] || { echo "expected header + 50,000 rows, got $lines"; exit 1; }
case "$first" in paris,*) ;; *) echo "first data row is not a paris row: $first"; exit 1 ;; esac

zip_url="http://127.0.0.1:$PORT/export?path=f.csv&archive=zip&parts=3&limit=50000&where=city%3Dparis"
zip_code=$(curl -s -o /dev/null -w '%{http_code}' "$zip_url")
echo "filtered pack: code=$zip_code"
# The packer only takes a plain whole-sheet copy; a filter must be refused rather than silently
# packed as something else.
[ "$zip_code" = "400" ] || { echo "expected the packer to refuse a filter (400), got $zip_code"; exit 1; }
echo "filtered_parts=ok"
