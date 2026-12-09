#!/usr/bin/env bash
# Does every packaged volume hold the same bytes as the window it came from?
#
# A volume is supposed to be a byte copy of the sheet: same bytes, same order, one header
# per volume. A regression here is silent data damage (`182.90` became `182.9` for 9.9% of
# rows before the copy path was fixed), so it is worth one command that answers it for a
# whole sheet instead of a spot check.
#
#   bash scripts/check_volume_crc.sh big.csv 100000
#   CSVX_CRC_API=http://127.0.0.1:8787 CSVX_CRC_WORK=/tmp/crc bash scripts/check_volume_crc.sh big.csv
set -euo pipefail

SHEET="${1:?usage: check_volume_crc.sh <sheet> [rows-per-volume]}"
ROWS="${2:-100000}"
API="${CSVX_CRC_API:-http://127.0.0.1:8787}"
WORK="${CSVX_CRC_WORK:-$(mktemp -d -t csvx-crc)}"
trap 'rm -rf "$WORK"' EXIT
mkdir -p "$WORK/window" "$WORK/parts"

total=$(curl -sf "$API/rows?path=$(python3 -c "import urllib.parse,sys; print(urllib.parse.quote(sys.argv[1]))" "$SHEET")&count=0" \
  | python3 -c 'import json,sys; print(json.load(sys.stdin)["total"])')
volumes=$(( (total + ROWS - 1) / ROWS ))
echo "sheet=$SHEET rows=$total rows_per_volume=$ROWS volumes=$volumes"

for ((i = 0; i < volumes; i++)); do
  curl -sf -o "$WORK/window/w$((i + 1)).csv" "$API/export?path=$(python3 -c "import urllib.parse,sys; print(urllib.parse.quote(sys.argv[1]))" "$SHEET")&limit=$ROWS&start=$((i * ROWS))"
done
# `limit` must travel with `parts`: volumes are `limit` rows each, and /export refuses a
# parts count smaller than the sheet needs (422). Without it the default 100k limit asked for
# 50 volumes while parts said 10, so this script's own archive step was refused.
curl -sf -o "$WORK/archive.zip" "$API/export?path=$(python3 -c "import urllib.parse,sys; print(urllib.parse.quote(sys.argv[1]))" "$SHEET")&archive=zip&parts=$volumes&limit=$ROWS"
unzip -q "$WORK/archive.zip" -d "$WORK/parts"

python3 - "$WORK" "$volumes" <<'PY'
import hashlib, pathlib, sys
work, volumes = pathlib.Path(sys.argv[1]), int(sys.argv[2])
windows = sorted((work / "window").glob("w*.csv"), key=lambda p: int(p.stem[1:]))
parts = sorted((work / "parts").glob("*.csv"), key=lambda p: int(p.stem.split("part")[-1]))
if len(windows) != volumes or len(parts) != volumes:
    raise SystemExit(f"expected {volumes} of each, got {len(windows)} windows and {len(parts)} parts")
bad = [w.name for w, p in zip(windows, parts)
       if hashlib.sha256(w.read_bytes()).hexdigest() != hashlib.sha256(p.read_bytes()).hexdigest()]
total = sum(len(p.read_bytes()) for p in parts)
if bad:
    print(f"volume_crc_mismatches={len(bad)} first={bad[:3]}")
    raise SystemExit(1)
print(f"volume_crc_mismatches=0 volumes={volumes} uncompressed_bytes={total}")
PY
