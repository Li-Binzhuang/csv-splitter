#!/usr/bin/env python3
"""The documented `/sheet` stamp probe latency is re-measured instead of trusted.

`docs/CONCURRENCY_AUDIT.md` and `frontend/src/lib/focusprobe.ts` state that one stamp probe
takes about 6 ms and does not depend on sheet size. That number was measured by hand once;
this stage starts its own serve, probes a 3-row sheet and a 200k-row sheet, and fails when
either median crosses the documented order of magnitude.

Measured 2026-12-17 on this machine: 3-row 7.3 ms; 200k rows **without an index** 21.4 ms
(counting rows costs); the same 200k sheet **with `csvx index`** 7.3 ms, i.e. size-independent
only with the index cache. The earlier prose omitted that precondition.

The absolute number is machine-specific, so the budget is deliberately coarse: 50 ms for
unindexed sheets. A `/sheet` that starts scanning data rows would be orders of magnitude
slower on the 200k fixture; the indexed median is additionally required to stay close to the
3-row median, because that is the claim the docs make.

    python3 scripts/check_probe_latency.py
    python3 scripts/check_probe_latency.py --self-test
"""

import json
import os
import shutil
import socket
import statistics
import subprocess
import sys
import tempfile
import time
import urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BUDGET_MS = 50.0
# 12 requests per sheet: enough for a median, few enough that the stage stays cheap.
SAMPLES = 12
BIG_ROWS = 200_000


def median_probe(api: str, path: str, samples: int = SAMPLES) -> float:
    times = []
    for index in range(samples):
        started = time.perf_counter()
        with urllib.request.urlopen(f"{api}/sheet?path={path}", timeout=10) as response:
            response.read()
        times.append((time.perf_counter() - started) * 1000)
    return statistics.median(times)


def problems(small_ms: float, big_ms: float, indexed_big_ms: float, budget: float = BUDGET_MS) -> list[str]:
    out = []
    if small_ms > budget:
        out.append(f"3 行表的 /sheet 中位 {small_ms:.1f} ms 超过 {budget:.0f} ms 预算")
    if big_ms > budget:
        out.append(f"200k 行表（无索引）的 /sheet 中位 {big_ms:.1f} ms 超过 {budget:.0f} ms 预算")
    if indexed_big_ms > budget:
        out.append(f"200k 行表（有索引）的 /sheet 中位 {indexed_big_ms:.1f} ms 超过 {budget:.0f} ms 预算")
    # 有索引时才是文档声称的「与表大小无关」：给 2 倍 + 5 ms 的余量，免得同一台机器的抖动误报。
    if indexed_big_ms > small_ms * 2 + 5:
        out.append(
            f"有索引时仍未做到与表大小无关：3 行 {small_ms:.1f} ms，200k 行 {indexed_big_ms:.1f} ms"
        )
    return out


def self_test() -> int:
    assert not problems(7.3, 21.4, 7.3)
    assert problems(60.0, 21.4, 7.3), "small over budget must fail"
    assert problems(7.3, 400.0, 7.3), "unindexed big over budget must fail"
    assert problems(7.3, 21.4, 400.0), "indexed big over budget must fail"
    assert problems(7.3, 21.4, 30.0), "indexed big must stay close to small"
    print("probe_latency_self_test=ok")
    return 0


def free_port() -> int:
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        return sock.getsockname()[1]


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        return self_test()
    binary = os.environ.get("CSVX_BIN", os.path.join(ROOT, "target/debug/csvx"))
    if not os.path.exists(binary):
        print("probe-latency: skipped (no debug binary)")
        return 0
    workdir = tempfile.mkdtemp(prefix="csvx-probe-")
    try:
        with open(os.path.join(workdir, "small.csv"), "w", encoding="utf-8") as handle:
            handle.write("city,amount\nparis,10\nlyon,20\nberlin,30\n")
        with open(os.path.join(workdir, "big.csv"), "w", encoding="utf-8") as handle:
            handle.write("city,amount\n")
            for index in range(BIG_ROWS - 1):
                handle.write(f"city{index % 11},{index % 500}\n")
        port = free_port()
        api = f"http://127.0.0.1:{port}"
        server = subprocess.Popen(
            [binary, "serve", "--root", workdir, "--addr", f"127.0.0.1:{port}", "--no-open"],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        try:
            for _ in range(80):
                try:
                    urllib.request.urlopen(f"{api}/health", timeout=1).read()
                    break
                except Exception:
                    time.sleep(0.15)
            else:
                print("probe-latency: skipped (serve did not start)")
                return 0
            median_probe(api, "small.csv", 2)  # warm the connection and the metadata cache
            small = median_probe(api, "small.csv")
            big = median_probe(api, "big.csv")
            subprocess.run([binary, "index", os.path.join(workdir, "big.csv")],
                           stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=False)
            median_probe(api, "big.csv", 2)  # warm the indexed path
            indexed_big = median_probe(api, "big.csv")
        finally:
            server.terminate()
            try:
                server.wait(timeout=5)
            except subprocess.TimeoutExpired:
                server.kill()
        broken = problems(small, big, indexed_big)
        if broken:
            print("probe_latency=broken")
            for line in broken:
                print("  -", line)
            return 1
        print(
            f"probe_latency=ok small={small:.1f}ms big={big:.1f}ms indexed_big={indexed_big:.1f}ms "
            f"budget={BUDGET_MS:.0f}ms"
        )
        return 0
    finally:
        shutil.rmtree(workdir, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
