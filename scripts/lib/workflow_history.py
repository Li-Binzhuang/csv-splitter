"""Keep a time series of the five workflow timings, not just a pass/fail.

The gate stage compares each step with twice its recorded value, which answers "is it twice as slow?"
but not "has it been creeping up for a week?". A budget hides exactly the drift people complain about,
so every run appends one row and the stage prints the direction.

    from lib.workflow_history import append, summary
    append({"at": "2026-12-09 18:30", "steps": {"open": 1430}, "total_ms": 7700, "machine": "darwin-arm64-10"})
"""

import json
import os

PATH = os.environ.get("CSVX_WORKFLOW_HISTORY") or os.path.join(
    os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))),
    "docs",
    "WORKFLOW_HISTORY.json",
)
KEEP = 60


def load() -> list[dict]:
    try:
        with open(PATH, encoding="utf-8") as handle:
            data = json.load(handle)
        return data if isinstance(data, list) else []
    except (OSError, ValueError):
        return []


def append(row: dict, keep: int = KEEP) -> list[dict]:
    rows = load()
    rows.append(row)
    rows = rows[-keep:]
    try:
        os.makedirs(os.path.dirname(PATH), exist_ok=True)
        with open(PATH, "w", encoding="utf-8") as handle:
            json.dump(rows, handle, ensure_ascii=False, indent=2)
            handle.write("\n")
    except OSError:
        pass
    return rows


def summary(rows: list[dict], step: str) -> dict:
    """{first, last, change} for one step over the recorded rows (same machine only)."""
    values = [
        row["steps"][step]
        for row in rows
        if isinstance(row.get("steps"), dict) and isinstance(row["steps"].get(step), (int, float))
    ]
    if not values:
        return {"first": None, "last": None, "change": None, "runs": 0}
    first, last = values[0], values[-1]
    change = round((last - first) / first, 3) if first else None
    return {"first": first, "last": last, "change": change, "runs": len(values)}


def line(rows: list[dict]) -> str:
    """One line for the gate log: the direction of each step over the recorded runs."""
    if not rows:
        return ""
    latest = rows[-1]
    machine = latest.get("machine", "")
    same = [row for row in rows if row.get("machine", machine) == machine]
    parts = []
    for step in ("open", "filter", "edit", "export", "reload"):
        stats = summary(same, step)
        if stats["last"] is None:
            continue
        direction = "持平"
        if stats["change"] is not None:
            if stats["change"] > 0.2:
                direction = f"↑{stats['change'] * 100:.0f}%"
            elif stats["change"] < -0.2:
                direction = f"↓{abs(stats['change']) * 100:.0f}%"
        parts.append(f"{step} {stats['first']}→{stats['last']}ms {direction}")
    return f"workflow_trend runs={len(same)}：" + "；".join(parts)


def self_test() -> int:
    failures = 0

    def check(name: str, ok: bool, detail: str = "") -> None:
        nonlocal failures
        print(f"{'PASS' if ok else 'FAIL'} {name}" + (f" — {detail}" if detail else ""))
        failures += 0 if ok else 1

    rows = [
        {"steps": {"open": 100, "filter": 200}, "machine": "m"},
        {"steps": {"open": 150, "filter": 210}, "machine": "m"},
    ]
    check("a step's change is measured against its first run", summary(rows, "open")["change"] == 0.5)
    check("a flat step reports no change", summary(rows, "filter")["change"] == 0.05)
    check("a missing step is not invented", summary(rows, "edit")["last"] is None)
    check("the line names the runs", line(rows).startswith("workflow_trend runs=2"))
    check("another machine is not mixed in", line(rows + [{"steps": {"open": 9}, "machine": "other"}]).count("open") == 1)
    print(f"workflow_history_self_test_failures={failures}")
    return 1 if failures else 0


if __name__ == "__main__":
    raise SystemExit(self_test())
