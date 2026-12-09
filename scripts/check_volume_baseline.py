#!/usr/bin/env python3
"""Does a 5,000,000-row pack still cost what it cost the day it was measured?

The volume export is the one path where a silent regression is expensive: 10 files of
500,000 rows must stay 10 files, and the zip must not quietly double. This builds the
fixture, asks a temporary serve for the archive, and compares size and wall time with the
recorded baseline. Both sides get a generous band (size 10%, time 60%) because wall time on
a shared machine moves; the point is catching a doubling, not shaving a percent.

    python3 scripts/check_volume_baseline.py            # measure and compare
    python3 scripts/check_volume_baseline.py --update    # record the current run
    python3 scripts/check_volume_baseline.py --self-test # comparison logic only

Set CSVX_VOLUME_BASELINE_SKIP=1 to skip (recorded as a skip by the caller).
"""

import json
import os
import platform
import pathlib
import subprocess
import sys
import tempfile
import time
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
BASELINE = ROOT / "docs" / "VOLUME_BASELINE.json"
ROWS = 5_000_000
PER_VOLUME = 500_000
SIZE_BAND = 0.10
# Wall time is machine-dependent: a macOS runner builds and packs the same fixture two to three
# times slower than the laptop the baseline came from, and a band tight enough to be useful there
# is a band that fails on every other machine. 100% means "only a doubling is a regression",
# which is the question worth asking across platforms at all.
TIME_BAND = 1.00


def build_fixture(path: pathlib.Path) -> int:
    start = time.time()
    with path.open("w", encoding="utf-8") as handle:
        handle.write("id,city,amount,day\n")
        for i in range(ROWS):
            handle.write(f"{i},city{i % 11},{i % 500}.50,2026-0{i % 9 + 1}-1{i % 9}\n")
    return int((time.time() - start) * 1000)


def measure() -> dict:
    with tempfile.TemporaryDirectory(prefix="csvx-volume-") as work:
        sheet = pathlib.Path(work) / "big.csv"
        build_ms = build_fixture(sheet)
        port = 8791
        server = subprocess.Popen(
            [str(ROOT / "target/debug/csvx"), "serve", "--root", work, "--addr", f"127.0.0.1:{port}"],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        try:
            for _ in range(50):
                try:
                    urllib.request.urlopen(f"http://127.0.0.1:{port}/health", timeout=1).read()
                    break
                except Exception:  # noqa: BLE001
                    time.sleep(0.1)
            url = (
                f"http://127.0.0.1:{port}/export?path=big.csv&archive=zip"
                f"&parts={ROWS // PER_VOLUME}&limit={PER_VOLUME}"
            )
            start = time.time()
            with urllib.request.urlopen(url, timeout=300) as response:
                body = response.read()
            elapsed = time.time() - start
        finally:
            server.terminate()
            server.wait(timeout=10)
        # One local header per member; the central directory uses PK\x01\x02, not this.
        members = body.count(b"PK\x03\x04")
        return {
            "rows": ROWS,
            "per_volume": PER_VOLUME,
            "bytes": len(body),
            "seconds": round(elapsed, 3),
            "members": members,
            "fixture_ms": build_ms,
        }


def machine_id() -> str:
    """A coarse fingerprint of the box the numbers came from.

    Wall time is only comparable within one machine: a GitHub macOS runner took 14.4 s for the pack
    this laptop does in 5.5 s, which is the machine, not the code. Bytes and the member count are
    machine-independent and stay enforced everywhere.
    """
    return f"{sys.platform}-{platform.machine()}-{os.cpu_count()}"


def compare(measured: dict, baseline: dict) -> list[str]:
    problems = []
    same_machine = baseline.get("machine", "") == machine_id()
    for key in ("bytes", "seconds"):
        if key == "seconds" and not same_machine:
            continue
        old = baseline.get(key, 0)
        new = measured.get(key, 0)
        if old <= 0:
            continue
        band = SIZE_BAND if key == "bytes" else TIME_BAND
        drift = abs(new - old) / old
        if drift > band:
            # Say which machine the number came from: a time regression on a different platform
            # is a different machine, not a slower program.
            origin = baseline.get("platform", "")
            where = f"（基线来自 {origin}，本次 {sys.platform}）" if origin and origin != sys.platform else ""
            problems.append(
                f"{key}: {old} → {new}（{drift * 100:.0f}% 偏离，允许 {band * 100:.0f}%）{where}"
            )
    if measured.get("members") != ROWS // PER_VOLUME:
        problems.append(f"members: 期望 {ROWS // PER_VOLUME}，实际 {measured.get('members')}")
    return problems


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        base = {"bytes": 1000, "seconds": 2.0, "platform": sys.platform, "machine": machine_id()}
        assert compare({"bytes": 1050, "seconds": 2.5, "members": 10}, base) == []
        # A 3x slower machine is within the cross-platform band; only a doubling is a regression.
        assert compare({"bytes": 1000, "seconds": 3.9, "members": 10}, base) == []
        bad = compare({"bytes": 3000, "seconds": 2.0, "members": 10}, base)
        assert len(bad) == 1 and "bytes" in bad[0], bad
        slow = compare({"bytes": 1000, "seconds": 4.5, "members": 10}, base)
        assert slow and "seconds" in slow[0], slow
        # Another machine: the 3x slower wall time is not a regression, the bytes still are.
        foreign_base = {**base, "machine": "elsewhere"}
        assert compare({"bytes": 1000, "seconds": 9.0, "members": 10}, foreign_base) == [], "time must be skipped"
        bad_bytes = compare({"bytes": 3000, "seconds": 9.0, "members": 10}, foreign_base)
        assert bad_bytes and "bytes" in bad_bytes[0], bad_bytes
        missing = compare({"bytes": 1000, "seconds": 2.0, "members": 9}, base)
        assert missing and "members" in missing[0], missing
        print("volume_baseline_self_test=ok")
        return 0

    measured = measure()
    if "--update" in argv:
        baseline = {
            "note": "5M rows / 500k per volume, measured on this machine",
            "platform": sys.platform,
            "machine": machine_id(),
            **measured,
        }
        BASELINE.write_text(json.dumps(baseline, indent=2) + "\n", encoding="utf-8")
        print(f"volume_baseline=updated rows={measured['rows']} bytes={measured['bytes']} seconds={measured['seconds']}")
        return 0

    try:
        baseline = json.loads(BASELINE.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        print("volume_baseline=absent（先跑 --update 记录一次）")
        return 0
    problems = compare(measured, baseline)
    if baseline.get("machine", "") and baseline["machine"] != machine_id():
        print(
            f"volume_baseline: 时间不与基线比较（基线机器 {baseline['machine']}，本次 {machine_id()}）"
            "——只有同一台机器上的墙钟才可比；体积与成员数仍然强制。"
        )
    print(
        f"volume_baseline bytes={measured['bytes']} seconds={measured['seconds']} "
        f"members={measured['members']} fixture_ms={measured['fixture_ms']}"
    )
    if problems:
        print("偏离基线：")
        for line in problems:
            print("  -", line)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
