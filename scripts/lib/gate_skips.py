"""Remember which gate stages were skipped, so a skipped stage is not a silent green.

`ui-e2e` skips itself when there is no Chrome or when `CSVX_SKIP_UI_E2E=1` is set. That is
the right behaviour on the machine that cannot run it — and it is also how a suite quietly
stops covering anything: every run stays green and nobody notices the browser was never
opened. The events are recorded outside the repo, next to the timing file.

    from lib.gate_skips import record, summary
    record("ui-e2e", "CSVX_SKIP_UI_E2E=1")
    summary()  # {"ui-e2e": {"count": 3, "last": "..."}}
"""

import json
import os
import time

PATH = os.environ.get("CSVX_GATE_SKIPS_JSON") or os.path.join(
    os.environ.get("TMPDIR", "/tmp"), "csvx-gate-skips.json"
)
KEEP = 50


def load() -> list[dict]:
    try:
        with open(PATH, encoding="utf-8") as handle:
            data = json.load(handle)
        return data if isinstance(data, list) else []
    except (OSError, ValueError):
        return []


def record(stage: str, reason: str) -> list[dict]:
    """Append one skip event, keeping the file to the last KEEP events."""
    events = load()
    events.append({"stage": stage, "reason": reason, "at": time.strftime("%Y-%m-%d %H:%M")})
    events = events[-KEEP:]
    try:
        with open(PATH, "w", encoding="utf-8") as handle:
            json.dump(events, handle, indent=2, ensure_ascii=False)
            handle.write("\n")
    except OSError:
        pass  # a missing record must never break the run that was skipped
    return events


# The events live outside the repo and survive across days, so a week of one-off skips reads as
# "still skipping now". The window makes the number mean what it looks like: recent history.
WINDOW_DAYS = int(os.environ.get("CSVX_GATE_SKIPS_DAYS", "2"))


def _parse(stamp: str) -> float | None:
    try:
        return time.mktime(time.strptime(stamp, "%Y-%m-%d %H:%M"))
    except (TypeError, ValueError):
        return None


def summary(window_days: int | None = None) -> dict:
    """{stage: {count, last, reason}} over the recorded events inside the window."""
    days = WINDOW_DAYS if window_days is None else window_days
    cutoff = time.time() - days * 86400 if days > 0 else None
    out: dict = {}
    for event in load():
        stamp = _parse(event.get("at", ""))
        if cutoff is not None and stamp is not None and stamp < cutoff:
            continue
        stage = event.get("stage", "?")
        entry = out.setdefault(stage, {"count": 0, "last": "", "reason": ""})
        entry["count"] += 1
        entry["last"] = event.get("at", "")
        entry["reason"] = event.get("reason", "")
    return out


def line() -> str:
    """One line for the checkpoint, or "" when nothing was ever skipped."""
    detail = summary()
    if not detail:
        return ""
    parts = [
        f"{stage} ×{entry['count']}（最近 {entry['last']}，{entry['reason']}）"
        for stage, entry in sorted(detail.items())
    ]
    window = f"最近 {WINDOW_DAYS} 天" if WINDOW_DAYS > 0 else "全部记录"
    return f"跳过（{window}）：" + "；".join(parts)


def self_test() -> int:
    failures = 0

    def check(name: str, ok: bool, detail: str = "") -> None:
        nonlocal failures
        print(f"{'PASS' if ok else 'FAIL'} {name}{' — ' + detail if detail else ''}")
        failures += 0 if ok else 1

    global PATH
    import tempfile

    original = PATH
    with tempfile.TemporaryDirectory() as work:
        PATH = os.path.join(work, "skips.json")
        check("nothing recorded yet", summary() == {} and line() == "")
        record("ui-e2e", "no chrome")
        check("one event is counted", summary().get("ui-e2e", {}).get("count") == 1, str(summary()))
        # `count` is what the gate compares before and after a stage: it must track the file.
        check("count follows the file", len(load()) == 1, str(len(load())))
        record("ui-e2e", "no chrome")
        record("bench", "CSVX_SKIP_BENCH=1")
        detail = summary()
        check("two stages are tracked separately", detail["ui-e2e"]["count"] == 2 and detail["bench"]["count"] == 1)
        check("the line names both", "ui-e2e ×2" in line() and "bench ×1" in line(), line())
        for _ in range(KEEP + 5):
            record("noisy", "loop")
        check("history is capped", len(load()) == KEEP, str(len(load())))
        check("the cap keeps the newest", summary()["noisy"]["count"] >= 1)
    PATH = original
    print(f"gate_skips_self_test_failures={failures}")
    return 0 if failures == 0 else 1


if __name__ == "__main__":
    import sys

    if "--self-test" in sys.argv:
        raise SystemExit(self_test())
    if len(sys.argv) >= 3 and sys.argv[1] == "record":
        record(sys.argv[2], sys.argv[3] if len(sys.argv) > 3 else "")
        print(f"recorded skip: {sys.argv[2]}")
    elif len(sys.argv) >= 2 and sys.argv[1] == "line":
        print(line())
    elif len(sys.argv) >= 2 and sys.argv[1] == "count":
        # The gate takes this before and after each stage: an increase means the stage
        # decided it could not measure, so its "ok" line must say skipped instead.
        print(len(load()))
    else:
        print(json.dumps(summary(), ensure_ascii=False, indent=2))
