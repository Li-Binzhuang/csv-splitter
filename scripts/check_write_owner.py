#!/usr/bin/env python3
"""Who may write this repository right now?

Two drivers can write here: the goal session (continuous) and the 2-hour
automation (fallback). They must never write at the same time, so both check the
same rule before touching the tree. This is that rule, executable:

    git status --porcelain 非空            → nobody writes (someone is mid-edit)
    last commit age < 90 min               → nobody writes (a writer is live)
    a fresh writer lock (< 15 min)         → nobody writes (a writer holds it)
    otherwise                              → the automation may write
    ... unless its last run failed        → needs_attention (exit 2)

The script is read-only: it never stages, commits or locks anything.

    python3 scripts/check_write_owner.py          # human line + exit code
    python3 scripts/check_write_owner.py --json   # machine answer
    python3 scripts/check_write_owner.py --runs /tmp/runs.json
    python3 scripts/check_write_owner.py --self-test

`--runs` takes the last automation runs (`{"runs":[{"status":"failed","at":<epoch>}]}`,
or a bare list). With no recent commit and a failed兜底 run, the answer is
`needs_attention` (exit 2) instead of silently handing the tree to an automation
that is not producing anything.

Exit status: 0 = this caller may write, 1 = leave the tree alone.
"""

import json
import os
import subprocess
import sys
import time

DEFAULT_AGE_MINUTES = 90
DEFAULT_LOCK_MINUTES = 15


def decide(
    age_minutes: float,
    dirty: bool,
    lock_fresh: bool,
    age_limit: float = DEFAULT_AGE_MINUTES,
    automation_failure: str | None = None,
) -> tuple[str, str]:
    """The rule, isolated so it can be tested without a repository."""
    if dirty:
        return ("none", "the working tree has uncommitted changes: another writer is mid-edit")
    if lock_fresh:
        return ("none", "a writer lock is fresh: someone holds the tree")
    if age_minutes < 0:
        # A commit dated in the future means a clock skew, not a live writer; say so
        # rather than reporting a negative age.
        return ("none", f"the last commit is dated {abs(age_minutes):.1f} min in the future: check the clock")
    if age_minutes < age_limit:
        return (
            "none",
            f"the last commit is {age_minutes:.1f} min old (< {age_limit:.0f}): a writer is live",
        )
    if automation_failure:
        return (
            "needs_attention",
            f"nothing has been written for {age_minutes:.1f} min and the fallback run {automation_failure}",
        )
    return ("automation", f"no commit for {age_minutes:.1f} min, clean tree, no lock")


def automation_failure(runs_path: str | None) -> str | None:
    """Describe the newest automation run when it failed, else None."""
    if not runs_path:
        return None
    try:
        with open(runs_path, encoding="utf-8") as handle:
            payload = json.load(handle)
    except (OSError, ValueError):
        return None
    runs = payload.get("runs") if isinstance(payload, dict) else payload
    if not isinstance(runs, list) or not runs:
        return None
    newest = runs[0]
    if not isinstance(newest, dict):
        return None
    status = str(newest.get("status", "")).lower()
    if status in ("failed", "error", "skipped"):
        return f"status={status}"
    return None


def git(repo: str, *args: str) -> str:
    result = subprocess.run(
        ["git", "-C", repo, *args], capture_output=True, text=True, check=False
    )
    if result.returncode != 0:
        raise SystemExit(f"git {' '.join(args)} failed: {result.stderr.strip()}")
    return result.stdout


def last_commit_age_minutes(repo: str) -> float:
    stamp = int(git(repo, "log", "-1", "--format=%ct").strip() or "0")
    return (time.time() - stamp) / 60.0


def is_dirty(repo: str) -> bool:
    return git(repo, "status", "--porcelain").strip() != ""


def lock_is_fresh(repo: str, limit: float = DEFAULT_LOCK_MINUTES) -> bool:
    lock = os.path.join(repo, ".git", "csvx-writer.lock")
    try:
        with open(lock, encoding="utf-8") as handle:
            payload = json.load(handle)
    except (OSError, ValueError):
        return False
    written = float(payload.get("at", 0))
    return (time.time() - written) / 60.0 < limit


def self_test() -> int:
    cases = [
        # (age, dirty, lock, expected owner)
        (5, False, False, "none"),
        (89.9, False, False, "none"),
        (90, False, False, "automation"),
        (300, False, False, "automation"),
        (5, True, False, "none"),
        (300, True, False, "none"),
        (300, False, True, "none"),
        (300, False, False, "automation"),
        (400, False, False, "needs_attention"),
        (-30, False, False, "none"),
    ]
    failures = 0
    for age, dirty, lock, expected in cases:
        failure = "status=failed" if expected == "needs_attention" else None
        owner, reason = decide(age, dirty, lock, automation_failure=failure)
        ok = owner == expected
        print(f"{'PASS' if ok else 'FAIL'} age={age} dirty={dirty} lock={lock} → {owner} ({reason})")
        failures += 0 if ok else 1
    print(f"write_owner_self_test_failures={failures}")
    return 0 if failures == 0 else 1


def main() -> int:
    if "--self-test" in sys.argv:
        return self_test()
    repo = next((arg for arg in sys.argv[1:] if not arg.startswith("-")), os.getcwd())
    age = last_commit_age_minutes(repo)
    dirty = is_dirty(repo)
    lock = lock_is_fresh(repo)
    runs_path = None
    if "--runs" in sys.argv:
        at = sys.argv.index("--runs")
        runs_path = sys.argv[at + 1] if len(sys.argv) > at + 1 else None
    failure = automation_failure(runs_path)
    owner, reason = decide(age, dirty, lock, automation_failure=failure)
    answer = {
        "repo": os.path.abspath(repo),
        "write_owner": owner,
        "reason": reason,
        "last_commit_age_minutes": round(age, 1),
        "dirty": dirty,
        "lock_fresh": lock,
        "automation_failure": failure,
    }
    if "--json" in sys.argv:
        print(json.dumps(answer, ensure_ascii=False))
    else:
        print(
            f"write_owner={owner} last_commit_age_min={age:.1f} dirty={dirty} lock={lock}"
        )
        print(f"reason: {reason}")
    if owner == "automation":
        return 0
    return 2 if owner == "needs_attention" else 1


if __name__ == "__main__":
    raise SystemExit(main())
