#!/usr/bin/env python3
"""Report whether the binary a script is about to trust is older than the sources.

    python3 scripts/check_build_freshness.py                       # debug, then release
    python3 scripts/check_build_freshness.py target/release/csvx   # one binary
    python3 scripts/check_build_freshness.py --self-test           # the comparison itself

Exit status: 0 fresh, 1 stale, 2 missing.
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from lib.build_freshness import staleness  # noqa: E402

EXIT = {"fresh": 0, "stale": 1, "missing": 2}


def self_test() -> int:
    import tempfile
    import time

    failures = 0

    def check(name: str, ok: bool, detail: str = "") -> None:
        nonlocal failures
        print(f"{'PASS' if ok else 'FAIL'} {name}{' — ' + detail if detail else ''}")
        failures += 0 if ok else 1

    with tempfile.TemporaryDirectory() as work:
        old = os.path.join(work, "old")
        new = os.path.join(work, "new")
        open(old, "w").close()
        open(new, "w").close()
        past = time.time() - 3600
        os.utime(old, (past, past))
        state, detail = staleness(old)
        check("an old binary with newer sources is stale", state == "stale", detail)
        state, detail = staleness(new)
        check("a fresh binary is fresh", state == "fresh", detail)
        stale_detail = staleness(old)[1]
        check(
            "the message names the file that moved",
            "crates/" in stale_detail or "Cargo" in stale_detail,
            stale_detail,
        )
        state, detail = staleness(os.path.join(work, "absent"))
        check("a missing binary is reported as missing", state == "missing", detail)

    print(f"build_freshness_self_test_failures={failures}")
    return 0 if failures == 0 else 1


def main() -> int:
    if "--self-test" in sys.argv:
        return self_test()
    targets = [arg for arg in sys.argv[1:] if not arg.startswith("--")] or [
        "target/debug/csvx",
        "target/release/csvx",
    ]
    worst = 0
    for binary in targets:
        state, detail = staleness(binary)
        print(f"{state:7} {detail}")
        worst = max(worst, EXIT[state])
    return worst


if __name__ == "__main__":
    raise SystemExit(main())
