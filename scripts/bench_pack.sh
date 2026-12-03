#!/usr/bin/env bash
# How fast is packing, and what does concurrency cost?
#
# The archive endpoint streams one volume at a time into a zip, so the interesting
# questions are (a) how much faster one pack is than fetching every volume by hand, and
# (b) what happens to the server's memory when several packs run at once. Both are
# measured here against a running `csvx serve`; nothing is faked or estimated.
#
#   bash scripts/bench_pack.sh <sheet> [concurrency...]
#   CSVX_BENCH_API=http://127.0.0.1:8787 bash scripts/bench_pack.sh huge.csv 1 3 8
set -euo pipefail

SHEET="${1:-huge.csv}"
shift || true
LEVELS=("$@")
[ ${#LEVELS[@]} -gt 0 ] || LEVELS=(1 3 8)
API="${CSVX_BENCH_API:-http://127.0.0.1:8787}"
ROWS="${CSVX_BENCH_ROWS:-100000}"
WORK="$(mktemp -d -t csvx-bench-pack)"
trap 'rm -rf "$WORK"' EXIT

TOTAL=$(curl -s "$API/rows?path=$SHEET&count=0" | python3 -c 'import json,sys; print(json.load(sys.stdin)["total"])')
PARTS=$(( (TOTAL + ROWS - 1) / ROWS ))
echo "sheet=$SHEET rows=$TOTAL volume_rows=$ROWS parts=$PARTS"

start=$(python3 -c 'import time; print(time.time())')
for i in $(seq 0 $((PARTS - 1))); do
  curl -s -o "$WORK/part$((i+1)).csv" "$API/export?path=$SHEET&limit=$ROWS&start=$((i * ROWS))"
done
end=$(python3 -c 'import time; print(time.time())')
loop=$(python3 -c "print(round($end - $start, 2))")
loop_bytes=$(du -sk "$WORK" | awk '{print $1}')
echo "volumes-by-hand: ${loop}s, ${loop_bytes} KB on disk, $PARTS files"

SERVER_PID="${CSVX_BENCH_PID:-}"
for level in "${LEVELS[@]}"; do
  rss_file=""
  if [ -n "$SERVER_PID" ]; then
    rss_file="$WORK/rss.$level"
    : > "$rss_file"
    # Bounded sampling: 400 × 0.15s = 60s is far longer than any pack here, and a bounded
    # loop cannot hang the script when the work finishes early.
    ( for _ in $(seq 1 400); do ps -o rss= -p "$SERVER_PID" >> "$rss_file" 2>/dev/null || break; sleep 0.15; done ) &
    sampler=$!
  fi
  start=$(python3 -c 'import time; print(time.time())')
  pids=()
  for i in $(seq 1 "$level"); do
    curl -s -o "$WORK/zip-$level-$i.zip" "$API/export?path=$SHEET&archive=zip&parts=$PARTS" &
    pids+=($!)
  done
  # Wait for the downloads only: a bare `wait` would also wait for the RSS sampler and
  # inflate every measurement by the sampler's own lifetime (it did, at first).
  wait "${pids[@]}"
  end=$(python3 -c 'import time; print(time.time())')
  if [ -n "$SERVER_PID" ]; then
    kill "$sampler" 2>/dev/null || true
  fi
  cost=$(python3 -c "print(round($end - $start, 2))")
  peak="n/a"
  if [ -s "$rss_file" ]; then
    peak=$(awk 'BEGIN{m=0} {if ($1>m) m=$1} END{printf "%.1f MB", m/1024}' "$rss_file")
  fi
  sizes=$(for f in "$WORK"/zip-$level-*.zip; do stat -f%z "$f" 2>/dev/null || stat -c%s "$f"; done | sort -u | tr '\n' ' ')
  echo "concurrent=$level: ${cost}s, peak RSS $peak, distinct sizes: $sizes"
done
