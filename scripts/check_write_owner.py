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


# The same rule, applied to a session that is about to write: a dirty tree only belongs
# to me if every changed path is one I claimed. Anything else may be another round's
# work in progress, and the honest answer is to wait, not to write over it.
DEFAULT_FOREIGN_MINUTES = 20


def decide_agent(
    dirty_paths: list[str],
    claimed_paths: list[str],
    newest_foreign_age_minutes: float | None,
    foreign_limit: float = DEFAULT_FOREIGN_MINUTES,
) -> tuple[str, str]:
    """mine / another_writer / orphan / clean, plus a reason."""
    if not dirty_paths:
        return ("clean", "the working tree is clean: nothing belongs to anyone yet")
    claimed = {path.strip() for path in claimed_paths if path.strip()}
    foreign = [path for path in dirty_paths if path not in claimed]
    if not foreign:
        return ("mine", f"all {len(dirty_paths)} dirty paths are in my claim")
    listed = ", ".join(sorted(foreign)[:3])
    if newest_foreign_age_minutes is None:
        return ("another_writer", f"unclaimed changes present ({listed}) and their age is unknown")
    if newest_foreign_age_minutes < 0:
        return ("another_writer", f"unclaimed changes ({listed}) are dated in the future: check the clock")
    if newest_foreign_age_minutes < foreign_limit:
        return (
            "another_writer",
            f"unclaimed changes ({listed}) were touched {newest_foreign_age_minutes:.1f} min ago (< {foreign_limit:.0f}): another round is writing",
        )
    return (
        "orphan",
        f"unclaimed changes ({listed}) are {newest_foreign_age_minutes:.1f} min old: nobody is writing them now",
    )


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


def dirty_paths(repo: str) -> list[str]:
    out = git(repo, "status", "--porcelain")
    paths = []
    for line in out.splitlines():
        raw = line[3:].strip()
        if " -> " in raw:  # a rename reports both sides
            raw = raw.split(" -> ", 1)[1]
        if raw:
            paths.append(raw.strip('"'))
    return paths


def newest_foreign_age_minutes(repo: str, paths: list[str]) -> float | None:
    """Age of the most recently touched unclaimed file, in minutes."""
    if not paths:
        return None
    now = time.time()
    ages = []
    for path in paths:
        full = os.path.join(repo, path)
        try:
            ages.append((now - os.path.getmtime(full)) / 60.0)
        except OSError:
            continue
    return min(ages) if ages else None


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
    agent_cases = [
        # (dirty paths, claimed paths, newest foreign age, expected)
        ([], [], None, "clean"),
        (["a.py"], ["a.py"], None, "mine"),
        (["a.py", "b.py"], ["a.py"], 3, "another_writer"),
        (["a.py", "b.py"], ["a.py"], 45, "orphan"),
        (["a.py"], ["a.py"], None, "mine"),
        (["b.py"], [], None, "another_writer"),
        (["b.py"], [], -5, "another_writer"),
    ]
    for dirty, claim, age, expected in agent_cases:
        owner, reason = decide_agent(dirty, claim, age)
        ok = owner == expected
        print(f"{'PASS' if ok else 'FAIL'} agent dirty={dirty} claim={claim} → {owner} ({reason})")
        failures += 0 if ok else 1
    print(f"write_owner_self_test_failures={failures}")
    return 0 if failures == 0 else 1


def main() -> int:
    if "--self-test" in sys.argv:
        return self_test()
    if "--agent" in sys.argv:
        repo = next((arg for arg in sys.argv[1:] if not arg.startswith("-")), os.getcwd())
        if "--repo" in sys.argv:
            at = sys.argv.index("--repo")
            repo = sys.argv[at + 1]
        claims = [sys.argv[i + 1] for i, arg in enumerate(sys.argv) if arg == "--claim" and i + 1 < len(sys.argv)]
        paths = dirty_paths(repo)
        foreign = [path for path in paths if path not in set(claims)]
        owner, reason = decide_agent(paths, claims, newest_foreign_age_minutes(repo, foreign))
        if "--json" in sys.argv:
            print(json.dumps({"write_owner": owner, "reason": reason, "dirty": paths, "claimed": claims}, ensure_ascii=False))
        else:
            print(f"agent_write_owner={owner}")
            print(f"reason: {reason}")
        return 0 if owner in ("clean", "mine", "orphan") else 1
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
