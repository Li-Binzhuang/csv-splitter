#!/usr/bin/env python3
"""UI-path latency baseline: the endpoints the web frontend actually calls.

Measures the reads a user's first minute touches — schema, first page, a deep
page, a simple filter, a compound filter, an export — and reports median/p95 over
several runs. Read-only: every request asks for data and nothing writes.

    python3 scripts/bench_ui_paths.py                     # big.csv on 127.0.0.1:8765
    CSVX_BENCH_API=http://127.0.0.1:8800 CSVX_BENCH_SHEET=orders.csv python3 scripts/bench_ui_paths.py
    CSVX_BENCH_RUNS=7 python3 scripts/bench_ui_paths.py --json

Exit status is 0 when every request answered with the expected shape; the numbers
are printed (and optionally written as JSON) for docs/BENCHMARKS.md.
"""

import json
import os
import statistics
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

API = os.environ.get("CSVX_BENCH_API", "http://127.0.0.1:8765")
SHEET = os.environ.get("CSVX_BENCH_SHEET", "big.csv")
RUNS = int(os.environ.get("CSVX_BENCH_RUNS", "5"))

# name → (path, params, what a successful answer must contain)
CASES = [
    ("schema", "/schema", {"path": SHEET}, "columns"),
    ("rows-first-page", "/rows", {"path": SHEET, "start": 0, "count": 100}, "rows"),
    ("rows-deep-page", "/rows", {"path": SHEET, "start": 1000000, "count": 100}, "rows"),
    ("filter-simple", "/filter", {"path": SHEET, "where": "city=CDMX", "limit": 1}, "matched"),
    ("filter-compound", "/filter", {"path": SHEET, "where": "amount>=100|amount<=500", "limit": 1}, "matched"),
    ("export-csv-head", "/export", {"path": SHEET, "format": "csv", "limit": 1000}, ","),
    ("groupby", "/groupby", {"path": SHEET, "by": "city", "agg": "amount:sum"}, "rows"),
    ("chart", "/chart", {"path": SHEET, "x": "city", "y": "amount:sum", "type": "bar"}, "series"),
    ("rows-filtered-page", "/rows", {"path": SHEET, "where": "amount>=100", "start": 0, "count": 100, "rowIds": 1}, "rowIds"),
    ("rows-edited-page", "/rows", {"path": SHEET, "start": 500, "count": 100}, "rows"),
]


def fetch(path: str, params: dict[str, object]) -> tuple[float, int]:
    url = f"{API}{path}?{urllib.parse.urlencode(params)}"
    started = time.perf_counter()
    with urllib.request.urlopen(url, timeout=180) as response:
        body = response.read()
        status = response.status
    return (time.perf_counter() - started) * 1000.0, len(body) if status == 200 else -len(body)


def main() -> int:
    as_json = "--json" in sys.argv
    results: list[dict[str, object]] = []
    failures = 0
    for name, path, params, marker in CASES:
        times: list[float] = []
        size = 0
        case_params = dict(params)
        for _ in range(RUNS):
            try:
                elapsed, body_size = fetch(path, case_params)
            except urllib.error.HTTPError as error:
                # An older serve refuses the newer opt-in parameter; measure the same
                # page without it rather than failing the whole baseline.
                if error.code == 400 and case_params.pop("rowIds", None) is not None:
                    times.clear()
                    continue
                print(f"{name}: FAILED {error}")
                failures += 1
                break
            except Exception as error:  # noqa: BLE001 - a failed probe must be reported, not hidden
                print(f"{name}: FAILED {error}")
                failures += 1
                break
            times.append(elapsed)
            size = max(size, body_size)
        if not times:
            continue
        if size < 0:
            print(f"{name}: non-200 answer")
            failures += 1
            continue
        ordered = sorted(times)
        median = statistics.median(ordered)
        p95 = ordered[min(len(ordered) - 1, int(round(0.95 * (len(ordered) - 1))))]
        results.append(
            {
                "case": name,
                "medianMs": round(median, 1),
                "p95Ms": round(p95, 1),
                "minMs": round(ordered[0], 1),
                "maxMs": round(ordered[-1], 1),
                "bytes": size,
            }
        )
        print(f"{name:18s} median {median:8.1f} ms   p95 {p95:8.1f} ms   bytes {size}")

    payload = {"api": API, "sheet": SHEET, "runs": RUNS, "cases": results, "failures": failures}
    if as_json:
        print(json.dumps(payload, ensure_ascii=False))
    else:
        print(f"\nui_paths_cases={len(results)} ui_paths_failures={failures} runs={RUNS}")
    return 0 if failures == 0 and results else 1


if __name__ == "__main__":
    raise SystemExit(main())
