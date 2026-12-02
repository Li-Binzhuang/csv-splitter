#!/usr/bin/env python3
"""Every HTTP path the app and the harnesses use must exist on a real serve.

`scripts/endpoints.json` is the single list; this script starts a temporary `csvx serve`
with a tiny fixture and asks the server about each path. A route that was renamed or
removed fails here instead of at the end of somebody's 30-second UI timeout.

    python3 scripts/check_endpoints.py                 # start a temp serve, probe everything
    python3 scripts/check_endpoints.py --api URL       # probe an already-running serve
    python3 scripts/check_endpoints.py --self-test     # list checks, no server needed

Exit status: 0 when every path exists, 1 when one does not, 2 when no serve could be
reached at all (a different problem, and it should read as one).
"""

import http.client
import json
import os
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib.build_freshness import staleness  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MANIFEST = os.path.join(ROOT, "scripts", "endpoints.json")


def load_endpoints() -> dict:
    with open(MANIFEST, encoding="utf-8") as handle:
        return json.load(handle)["endpoints"]


def binary() -> str:
    override = os.environ.get("CSVX_BIN")
    if override:
        return override
    # Debug first: it is the build a developer just made. A stale release binary once made
    # a whole night of results meaningless.
    for candidate in ("target/debug/csvx", "target/release/csvx"):
        path = os.path.join(ROOT, candidate)
        if os.access(path, os.X_OK):
            return path
    raise SystemExit("no csvx binary: build one or set CSVX_BIN")


def free_port() -> int:
    import socket

    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        return probe.getsockname()[1]


def probe(port: int, path: str, method: str) -> int:
    try:
        connection = http.client.HTTPConnection("127.0.0.1", port, timeout=5)
        connection.request(method, path)
        status = connection.getresponse().status
        connection.close()
        return status
    except OSError:
        return 0


def wait_ready(port: int, attempts: int = 80) -> bool:
    for _ in range(attempts):
        if probe(port, "/health", "GET") == 200:
            return True
        time.sleep(0.1)
    return False


def missing_paths(port: int, endpoints: dict) -> list[str]:
    """Paths that answer 404 to both GET and POST — the serve's way of saying "no route".

    A real route answers 400 (bad request) or 405 (wrong method); only an unknown one is
    404 twice. `POST /rows` alone is 404 even though the route exists, which is why one
    method is not enough to judge by.
    """
    missing = []
    for name, path in endpoints.items():
        if path == "/":
            continue
        if probe(port, path, "GET") != 404:
            continue
        if probe(port, path, "POST") != 404:
            continue
        missing.append(f"{name}={path}")
    return missing


def self_test() -> int:
    endpoints = load_endpoints()
    failures = 0

    def check(name: str, ok: bool, detail: str = "") -> None:
        nonlocal failures
        print(f"{'PASS' if ok else 'FAIL'} {name}{' — ' + detail if detail else ''}")
        failures += 0 if ok else 1

    check("the manifest has the paths the app calls", all(
        name in endpoints for name in ("rows", "export", "journal", "listFiles", "cell", "schema")
    ), str(sorted(endpoints))[:120])
    check("every path is absolute", all(value.startswith("/") for value in endpoints.values()))
    check("no two names share a path", len(set(endpoints.values())) == len(endpoints))
    check("the manifest is not empty", len(endpoints) >= 20, str(len(endpoints)))
    print(f"endpoints_self_test_failures={failures}")
    return 0 if failures == 0 else 1


def main() -> int:
    if "--self-test" in sys.argv:
        return self_test()
    endpoints = load_endpoints()

    if "--api" in sys.argv:
        url = sys.argv[sys.argv.index("--api") + 1]
        host, _, port_text = url.split("//")[-1].partition(":")
        port = int(port_text or "80")
        if not wait_ready(port, attempts=10):
            print(f"endpoints: nothing answering at {url}")
            return 2
        missing = missing_paths(port, endpoints)
        print(f"endpoints_checked={len(endpoints) - 1} missing={missing}")
        return 0 if not missing else 1

    state, detail = staleness(binary())
    if state == "stale":
        print(f"endpoints: WARNING {detail}")

    work = tempfile.mkdtemp(prefix="csvx-endpoints-")
    with open(os.path.join(work, "probe.csv"), "w", encoding="utf-8") as handle:
        handle.write("id,city\n1,CDMX\n")
    port = free_port()
    server = subprocess.Popen(
        [binary(), "serve", "--root", work, "--addr", f"127.0.0.1:{port}"],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    try:
        if not wait_ready(port):
            print("endpoints: the serve did not become ready")
            return 2
        missing = missing_paths(port, endpoints)
        print(f"endpoints_checked={len(endpoints) - 1} missing={missing}")
        if missing:
            print("  a renamed or removed route shows up here; fix scripts/endpoints.json or the serve")
            return 1
        return 0
    finally:
        server.terminate()
        server.wait(timeout=10)


if __name__ == "__main__":
    raise SystemExit(main())
