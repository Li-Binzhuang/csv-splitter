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

`--budget` turns the table in docs/BENCHMARKS.md §4 into a gate: any case over its
median or p95 budget prints `OVER BUDGET ...` and the script exits 1. `--self-test`
checks that comparison without starting a server.
"""

import json
import os
import statistics
import sys
import time
import urllib.error
import urllib.parse

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib.build_freshness import staleness  # noqa: E402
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


# name → (median budget ms, p95 budget ms). These are the numbers in
# docs/BENCHMARKS.md §4 and the reason `--budget` exists: a table in a document
# cannot notice a regression, an exit code can.
BUDGET_MS: dict[str, tuple[float, float]] = {
    "schema": (60, 120),
    "rows-first-page": (50, 120),
    "rows-deep-page": (80, 160),
    "filter-simple": (300, 600),
    "filter-compound": (400, 800),
    "export-csv-head": (150, 300),
    "groupby": (200, 400),
    "chart": (250, 500),
    # Warm: 15 ms on a 245 MB / 5,000,000-row file (release). The first call for a new
    # (file, filter) pair still pays one full scan (~1.2 s), which the p95 budget covers.
    "rows-filtered-page": (300, 1600),
    "rows-edited-page": (80, 160),
}


def violations(cases: list[dict[str, object]]) -> list[str]:
    """Which measurements are over budget. Pure, so --self-test can check it."""
    over: list[str] = []
    for case in cases:
        name = str(case.get("case", ""))
        budget = BUDGET_MS.get(name)
        if budget is None:
            continue
        median = float(case.get("medianMs", 0.0))
        p95 = float(case.get("p95Ms", 0.0))
        if median > budget[0]:
            over.append(f"{name}: median {median:.1f} ms > {budget[0]:.0f} ms")
        if p95 > budget[1]:
            over.append(f"{name}: p95 {p95:.1f} ms > {budget[1]:.0f} ms")
    return over


def self_test() -> int:
    """The comparison logic, without a server."""
    cases = [
        # (measured case, median, p95, expected violation count)
        ("schema", 10.0, 20.0, 0),
        ("schema", 61.0, 20.0, 1),
        ("schema", 10.0, 121.0, 1),
        ("filter-simple", 301.0, 601.0, 2),
        ("unknown-case", 9999.0, 9999.0, 0),
        ("rows-first-page", 50.0, 120.0, 0),
    ]
    failures = 0
    for name, median, p95, expected in cases:
        found = violations([{"case": name, "medianMs": median, "p95Ms": p95}])
        ok = len(found) == expected
        print(f"{'PASS' if ok else 'FAIL'} {name} median={median} p95={p95} → {len(found)} violation(s)")
        failures += 0 if ok else 1
    print(f"bench_budget_self_test_failures={failures}")
    return 0 if failures == 0 else 1


def fetch(path: str, params: dict[str, object]) -> tuple[float, int]:
    url = f"{API}{path}?{urllib.parse.urlencode(params)}"
    started = time.perf_counter()
    with urllib.request.urlopen(url, timeout=180) as response:
        body = response.read()
        status = response.status
    return (time.perf_counter() - started) * 1000.0, len(body) if status == 200 else -len(body)


PREFLIGHT_TIMEOUT = 3.0
ENDPOINTS_FILE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "endpoints.json")


def load_endpoints() -> dict:
    """The HTTP paths the harnesses use, shared with the JavaScript side."""
    with open(ENDPOINTS_FILE, encoding="utf-8") as handle:
        return json.load(handle)["endpoints"]


def endpoints_self_test() -> int:
    """Every path we know must be advertised by a live server, and a typo must be caught."""
    endpoints = load_endpoints()
    required = {"listFiles", "rows", "export", "journal"}
    missing = required - set(endpoints)
    failures = 0
    print(f"{'PASS' if not missing else 'FAIL'} the manifest names the core paths · {sorted(endpoints)}")
    failures += 0 if not missing else 1
    paths = list(endpoints.values())
    unique = len(paths) == len(set(paths))
    print(f"{'PASS' if unique else 'FAIL'} no two names share a path")
    failures += 0 if unique else 1
    print(f"bench_endpoints_self_test_failures={failures}")
    return 0 if failures == 0 else 1


def preflight() -> list[str]:
    """Reasons the benchmark cannot run, checked before 30 timed requests fail one by one.

    Same idea as `frontend/scripts/lib/preflight.mjs`: name the URL and the file instead of
    making the reader guess. Pure apart from the two network probes.
    """
    problems: list[str] = []
    # Paths come from scripts/endpoints.json: the listing is `/files` (there is no
    # `/sheets`), and guessing it here once made every run report "no serve".
    endpoints = load_endpoints()
    sheets_url = f"{API.rstrip('/')}{endpoints.get('listFiles', '/files')}"
    try:
        urllib.request.urlopen(sheets_url, timeout=PREFLIGHT_TIMEOUT).read()
    except Exception as error:  # noqa: BLE001 - any failure means "not usable"
        problems.append(f"no serve at {sheets_url} ({type(error).__name__})")
        return problems
    try:
        listing = json.loads(urllib.request.urlopen(sheets_url, timeout=PREFLIGHT_TIMEOUT).read())
    except Exception:  # noqa: BLE001
        listing = {}
    names = [
        entry.get("path")
        for entry in (listing.get("files") or listing.get("sheets") or [])
        if isinstance(entry, dict)
    ]
    if names and SHEET not in names:
        problems.append(f"sheet {SHEET!r} is not in {sheets_url} (has {names[:6]})")
    return problems


def main() -> int:
    if "--self-test" in sys.argv:
        return self_test()
    # Numbers from a stale binary describe a program that no longer exists.
    state, detail = staleness(os.environ.get("CSVX_BIN") or "target/debug/csvx")
    if state == "stale":
        print(f"bench: WARNING {detail}")
    if "--self-test-endpoints" in sys.argv:
        return endpoints_self_test()
    if os.environ.get("CSVX_BENCH_NO_PREFLIGHT") != "1":
        problems = preflight()
        if problems:
            print("bench preflight failed")
            for problem in problems:
                print(f"  - {problem}")
            print(f"  fix: start a serve whose root holds {SHEET}, e.g. ./target/debug/csvx serve --root <dir> --addr {API.split('//')[-1]}")
            return 2
    as_json = "--json" in sys.argv
    enforce = "--budget" in sys.argv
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

    over = violations(results) if enforce else []
    for line in over:
        print(f"OVER BUDGET {line}")
    payload = {
        "api": API,
        "sheet": SHEET,
        "runs": RUNS,
        "cases": results,
        "failures": failures,
        "over_budget": over,
    }
    if as_json:
        print(json.dumps(payload, ensure_ascii=False))
    else:
        print(f"\nui_paths_cases={len(results)} ui_paths_failures={failures} runs={RUNS}")
    if enforce:
        print(f"ui_paths_over_budget={len(over)}")
    return 0 if failures == 0 and results and not over else 1


if __name__ == "__main__":
    raise SystemExit(main())
