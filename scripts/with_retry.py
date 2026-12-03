#!/usr/bin/env python3
"""Run a command, retrying it a few times with exponential backoff.

The failure that cost us a night was not a code bug: one DNS lookup failed, the
provider call died, the turn ended, and thirteen hours of planned work never
happened. A transport error is almost always momentary, so the useful response is
to try the exact same step again — not to abandon the round.

    python3 scripts/with_retry.py --attempts 3 --base-delay 5 -- git push origin main

Exit code is the command's own code once it succeeds, or the last code it failed
with. Every failed attempt is printed to stderr with the delay that follows, so a
transcript still shows what happened after the fact.
"""

from __future__ import annotations

import argparse
import subprocess
import sys
import time


def run_with_retry(
    command: list[str],
    attempts: int = 3,
    base_delay: float = 5.0,
    sleep=time.sleep,
    runner=None,
) -> tuple[int, list[int]]:
    """Return (exit code, codes seen). Injected sleep/runner keep this testable."""
    caller = runner or (lambda cmd: subprocess.run(cmd, check=False).returncode)
    codes: list[int] = []
    for attempt in range(1, max(1, attempts) + 1):
        code = caller(command)
        codes.append(code)
        if code == 0:
            return 0, codes
        if attempt < attempts:
            delay = base_delay * (2 ** (attempt - 1))
            print(
                f"with_retry: attempt {attempt}/{attempts} failed (exit {code}); "
                f"retrying in {delay:g}s",
                file=sys.stderr,
            )
            sleep(delay)
    return codes[-1], codes


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="retry a command with exponential backoff")
    parser.add_argument("--attempts", type=int, default=3)
    parser.add_argument("--base-delay", type=float, default=5.0)
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args(argv)

    command = args.command
    if command and command[0] == "--":
        command = command[1:]
    if not command:
        parser.error("no command given; put it after --")

    code, codes = run_with_retry(command, attempts=args.attempts, base_delay=args.base_delay)
    if code != 0:
        print(f"with_retry: gave up after {len(codes)} attempt(s)", file=sys.stderr)
    return code


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
