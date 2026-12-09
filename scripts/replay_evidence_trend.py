#!/usr/bin/env python3
"""Replay the trend verdict over the real history, so the thresholds are testable.

`evidence.py` judges the last five rounds and calls it ok / drifting / worsening. Those
thresholds were chosen by reasoning, not by looking at what the project actually did — this
script walks the recorded history round by round and prints the verdict each point would have
produced, then checks the invariants a verdict must obey:

  * a verdict never claims ok while the recent mean is over budget;
  * worsening is never reported without either an over-budget mean or a rise from past half
    the budget;
  * the same history always replays to the same verdict (no hidden clock, no randomness).

    python3 scripts/replay_evidence_trend.py            # table + invariants
    python3 scripts/replay_evidence_trend.py --quiet     # invariants only
"""

import json
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))

from lib.evidence import DEFAULT_MAX_SHARE, DEFAULT_WINDOW, trend  # noqa: E402

HISTORY = ROOT / "docs" / "NIGHT_EVIDENCE.json"


def load() -> list[dict]:
    try:
        data = json.loads(HISTORY.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return []
    return data if isinstance(data, list) else []


def main(argv: list[str]) -> int:
    rows = load()
    if len(rows) < 3:
        print(f"evidence_replay=skip（历史只有 {len(rows)} 轮）")
        return 0

    problems: list[str] = []
    if not any("--quiet" in arg for arg in argv):
        print(f"{'轮次':>6}  {'均值':>6}  {'最新':>6}  判词")
    for end in range(3, len(rows) + 1):
        prefix = rows[:end]
        verdict = trend(prefix)
        mean = verdict["mean_share"]
        last = verdict["last_share"]
        if not any("--quiet" in arg for arg in argv):
            shown = f"{mean:.0%}" if isinstance(mean, (int, float)) else "—"
            print(f"{prefix[-1].get('round', '?'):>6}  {shown:>6}  {last:>6.2f}  {verdict['verdict']}")
        # Invariant 1: ok while over budget would be a lie about the number in front of us.
        if verdict["verdict"] == "ok" and isinstance(mean, (int, float)) and mean > DEFAULT_MAX_SHARE:
            problems.append(f"round {prefix[-1].get('round')}: ok with mean {mean:.0%}")
        # Invariant 2: worsening needs a reason it can name.
        if verdict["verdict"] == "worsening" and not (
            (isinstance(mean, (int, float)) and mean > DEFAULT_MAX_SHARE) or verdict.get("rising")
        ):
            problems.append(f"round {prefix[-1].get('round')}: worsening without over-budget or rise")
        # Invariant 3: replay is deterministic.
        again = trend(prefix)
        if again != verdict:
            problems.append(f"round {prefix[-1].get('round')}: replay is not deterministic")

    finals = {}
    for end in range(3, len(rows) + 1):
        finals[rows[end - 1].get("round")] = trend(rows[:end])["verdict"]
    counts = {name: list(finals.values()).count(name) for name in ("ok", "drifting", "worsening", "unknown")}
    print(
        f"evidence_replay rounds={len(rows)} window={DEFAULT_WINDOW} budget={DEFAULT_MAX_SHARE:.0%} "
        f"verdicts={counts}"
    )
    if problems:
        print("判词与判据不一致：")
        for line in problems:
            print("  -", line)
        return 1
    print("evidence_replay=ok")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
