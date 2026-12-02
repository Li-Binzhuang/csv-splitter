#!/usr/bin/env python3
"""Hammer `/rows` while edits land, and look for a page that is older than it claims.

The bug this exists for: a pager cached under a key that did not describe the operations it
was built from. The response said `operations: 40` while the row still showed the 39th
value — a lost edit that no single-threaded test could see, because the window is the gap
between reading the journal and reading the stamp used as the cache key.

    python3 scripts/stress_read_write.py                 # ~30 s, prints violations
    python3 scripts/stress_read_write.py --seconds 10 --writers 2 --readers 3
    python3 scripts/stress_read_write.py --strict        # exit 1 when a violation appears

A violation is printed with the exact response so it can be pasted into a bug report.
"""

import http.client
import json
import os
import subprocess
import sys
import tempfile
import threading
import time
import urllib.parse

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib.build_freshness import staleness  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DEFAULTS = {"seconds": 30.0, "writers": 1, "readers": 2, "edits": 2000}


def binary() -> str:
    """The binary to stress, preferring the one a developer just built.

    This used to prefer `target/release/csvx`, and a stale release binary made the harness
    report a bug that had already been fixed — a whole round was spent chasing it. The
    timestamp is printed too, so "which build was that?" is never a question again.
    """
    override = os.environ.get("CSVX_BIN")
    if override:
        return override
    candidates = ["target/debug/csvx", "target/release/csvx"]
    for relative in candidates:
        path = os.path.join(ROOT, relative)
        if os.access(path, os.X_OK):
            return path
    raise SystemExit("no csvx binary: build one or set CSVX_BIN")


def describe(path: str) -> str:
    try:
        built = os.path.getmtime(path)
        return f"{path} (built {time.strftime('%Y-%m-%d %H:%M', time.localtime(built))})"
    except OSError:
        return path


def free_port() -> int:
    import socket

    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        return probe.getsockname()[1]


def call(port: int, path: str, method: str = "GET") -> tuple[int, str]:
    connection = http.client.HTTPConnection("127.0.0.1", port, timeout=10)
    try:
        connection.request(method, path)
        response = connection.getresponse()
        return response.status, response.read().decode("utf-8", "replace")
    finally:
        connection.close()


def wait_ready(port: int, attempts: int = 100) -> bool:
    for _ in range(attempts):
        try:
            if call(port, "/health")[0] == 200:
                return True
        except OSError:
            pass
        time.sleep(0.1)
    return False


def main() -> int:
    options = dict(DEFAULTS)
    for flag, key in (
        ("--seconds", "seconds"),
        ("--writers", "writers"),
        ("--readers", "readers"),
        ("--edits", "edits"),
    ):
        if flag in sys.argv:
            options[key] = type(DEFAULTS[key])(sys.argv[sys.argv.index(flag) + 1])
    strict = "--strict" in sys.argv
    # Contention matters: the race needs a write to land inside a read's window, and on an
    # idle machine that rarely happens. `--load N` spins N busy threads to make the window
    # as wide as it is on a loaded CI box.
    load = int(sys.argv[sys.argv.index("--load") + 1]) if "--load" in sys.argv else 0

    work = tempfile.mkdtemp(prefix="csvx-stress-")
    rows = 4
    with open(os.path.join(work, "t.csv"), "w", encoding="utf-8") as handle:
        handle.write("city,amount\n")
        for index in range(rows):
            handle.write(f"R{index},1\n")

    chosen = binary()
    print(f"stress: binary {describe(chosen)}")
    # A stale binary once cost a whole night of wrong conclusions: say it out loud.
    state, detail = staleness(chosen)
    if state != "fresh":
        print(f"stress: WARNING {detail}")
        if "--strict-fresh" in sys.argv:
            print("stress: refusing to run against a stale build (drop --strict-fresh to ignore)")
            return 3
    port = free_port()
    # `--debug` keeps the server's stderr so a violation can be read back to the request
    # that produced it, instead of guessing which layer lost the operation.
    debug = "--debug" in sys.argv
    log = open(os.path.join(work, "server.log"), "w") if debug else subprocess.DEVNULL
    env = dict(os.environ, CSVX_DEBUG_ROWS="1") if debug else None
    server = subprocess.Popen(
        [binary(), "serve", "--root", work, "--addr", f"127.0.0.1:{port}"],
        stdout=subprocess.DEVNULL,
        stderr=log,
        env=env,
    )
    stop = threading.Event()
    violations: list[str] = []
    counts = {"writes": 0, "reads": 0}
    lock = threading.Lock()

    def writer(slot: int) -> None:
        """Column `city` of row `slot + 1` moves forward only: V0, V1, V2 …"""
        row = slot + 1
        for index in range(options["edits"]):
            if stop.is_set():
                return
            value = f"V{index}"
            # `action` is a POST parameter: GET /edit only reports the journal.
            path = f"/edit?path=t.csv&action=set&row={row}&col=city&value={value}"
            status, _ = call(port, path, "POST")
            if status != 200:
                with lock:
                    violations.append(f"edit failed: {status} {path}")
                return
            with lock:
                counts["writes"] += 1

    def reader() -> None:
        """Two checks, both exact:

        * a row's value never goes backwards for one reader (staleness would do that);
        * with a single writer, the page's `operations` count pins the value exactly —
          every operation targets row 1, so `operations = k` implies `V{k-1}`. A page that
          says 40 and shows V38 is the stale-pager bug, and says so immediately.
        """
        last_seen: dict[int, int] = {}
        while not stop.is_set():
            status, body = call(port, "/rows?path=t.csv&start=0&count=4")
            if status != 200:
                with lock:
                    violations.append(f"read failed: {status}")
                stop.set()
                return
            with lock:
                counts["reads"] += 1
            try:
                payload = json.loads(body)
            except ValueError:
                with lock:
                    violations.append(f"unparsable rows: {body[:200]}")
                stop.set()
                return
            if not payload.get("edited"):
                continue  # nothing written yet
            operations = payload.get("operations", 0)
            for index, cell in enumerate(payload.get("rows", [])):
                if not cell or not isinstance(cell[0], str) or not cell[0].startswith("V"):
                    continue
                value = int(cell[0][1:])
                previous = last_seen.get(index)
                if previous is not None and value < previous:
                    with lock:
                        violations.append(
                            f"went backwards: row {index} was V{previous}, now V{value} "
                            f"(operations={operations})"
                        )
                last_seen[index] = value
                if options["writers"] == 1 and index == 0 and value != operations - 1:
                    # Ask the journal what it actually holds, so the finding says whether
                    # the count is wrong or the page is: guessing wastes a whole round.
                    _, journal_body = call(port, "/journal?path=t.csv")
                    try:
                        journal = json.loads(journal_body)
                    except ValueError:
                        journal = {}
                    count = journal.get("count")
                    last = (journal.get("operations") or [""])[-1]
                    with lock:
                        violations.append(
                            f"stale page: operations={operations} implies V{operations - 1}, "
                            f"row shows V{value}; journal count={count} last={last!r} "
                            f"damaged={payload.get('damaged')}"
                        )

    def burner() -> None:
        while not stop.is_set():
            sum(index * index for index in range(20_000))

    threads = [threading.Thread(target=writer, args=(slot,), daemon=True) for slot in range(options["writers"])]
    threads += [threading.Thread(target=burner, daemon=True) for _ in range(load)]
    threads += [threading.Thread(target=reader, daemon=True) for _ in range(options["readers"])]
    started = time.time()
    try:
        if not wait_ready(port):
            print("stress: the serve never became ready")
            return 2
        for thread in threads:
            thread.start()
        while time.time() - started < options["seconds"] and not stop.is_set():
            if not any(thread.is_alive() for thread in threads[: options["writers"]]):
                break
            time.sleep(0.05)
        stop.set()
        for thread in threads:
            thread.join(timeout=5)
    finally:
        server.terminate()
        server.wait(timeout=10)

    if debug:
        print(f"stress: server log at {os.path.join(work, 'server.log')}")
    elapsed = time.time() - started
    print(
        f"stress: {counts['writes']} writes, {counts['reads']} reads in {elapsed:.1f}s "
        f"({options['writers']} writer(s), {options['readers']} reader(s))"
    )
    if violations:
        print(f"stress: {len(violations)} violation(s)")
        for item in violations[:5]:
            print(f"  - {item}")
        return 1 if strict else 0
    print("stress: no inconsistent page seen")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
