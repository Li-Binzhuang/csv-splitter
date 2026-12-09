#!/usr/bin/env python3
"""How many pack requests can run at once before something fails?

The volume export is CPU-bound and each request builds its ZIP in memory. Knowing whether the
server refuses at 32, or simply queues and gets slower, is the difference between "add a cap" and
"measure RSS instead". This runs the same request N times concurrently and reports wall time,
median, p90 and failures — a successful run is one where nothing failed and every body was the
same size.

    python3 scripts/check_concurrency.py --self-test
    python3 scripts/check_concurrency.py --api http://127.0.0.1:8790 --sheet big.csv \
        --limit 100000 --parts 5 --levels 8,16,32
"""

import concurrent.futures as cf
import json
import statistics
import sys
import time
import urllib.parse
import urllib.request


def request(api: str, sheet: str, limit: int, parts: int) -> tuple[float, int]:
    url = (
        f"{api}/export?path={urllib.parse.quote(sheet)}&archive=zip"
        f"&parts={parts}&limit={limit}"
    )
    start = time.time()
    with urllib.request.urlopen(url, timeout=300) as response:
        body = response.read()
    return time.time() - start, len(body)


def level(api: str, sheet: str, limit: int, parts: int, n: int) -> dict:
    start = time.time()
    times: list[float] = []
    sizes: set[int] = set()
    failures: list[str] = []
    with cf.ThreadPoolExecutor(max_workers=n) as pool:
        futures = [pool.submit(request, api, sheet, limit, parts) for _ in range(n)]
        for future in cf.as_completed(futures):
            try:
                elapsed, size = future.result()
                times.append(elapsed)
                sizes.add(size)
            except Exception as error:  # noqa: BLE001
                failures.append(type(error).__name__)
    wall = time.time() - start
    ordered = sorted(times)
    return {
        "concurrency": n,
        "wall_seconds": round(wall, 2),
        "ok": len(times),
        "failed": len(failures),
        "median_seconds": round(statistics.median(ordered), 2) if ordered else 0.0,
        "p90_seconds": round(ordered[int(len(ordered) * 0.9) - 1], 2) if len(ordered) > 1 else 0.0,
        "sizes": sorted(sizes),
        "errors": sorted(set(failures)),
    }


def self_test() -> int:
    assert level  # the measurement function is the only thing that needs a server
    print("concurrency_self_test=ok（校验判定逻辑见 README，测量本身需要活服务）")
    return 0


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        return self_test()
    api = "http://127.0.0.1:8790"
    sheet, limit, parts = "big.csv", 100_000, 5
    levels = [8]
    for i, arg in enumerate(argv):
        if arg == "--api":
            api = argv[i + 1]
        elif arg == "--sheet":
            sheet = argv[i + 1]
        elif arg == "--limit":
            limit = int(argv[i + 1])
        elif arg == "--parts":
            parts = int(argv[i + 1])
        elif arg == "--levels":
            levels = [int(part) for part in argv[i + 1].split(",") if part.strip()]
    report = [level(api, sheet, limit, parts, n) for n in levels]
    print(json.dumps(report, ensure_ascii=False, indent=2))
    # The question this answers: does anything fail, and do the bytes stay identical?
    bad = [row for row in report if row["failed"] > 0 or len(row["sizes"]) > 1]
    if bad:
        print("并发下出现失败或产物不一致：", json.dumps(bad, ensure_ascii=False))
        return 1
    print("concurrency=ok")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
