#!/usr/bin/env python3
"""Is the evidence getting better, or just being restated?

`docs/NIGHT_EVIDENCE.json` records one row per round: how many evidence lines named a
test or a probe (`named`), how many did not (`pending`), and the share. The checkpoint
prints the last number; nothing watched the *trend*, so a project could slide from 12%
unverified to 50% one green gate at a time.

This module reads that history and answers with a verdict instead of a number.

    python3 scripts/lib/evidence.py --self-test
"""

import json
import sys

# A gate that fails at 50% on one round can be passed by having one good round; the mean
# over a window is what stops the slide. Five rounds is roughly a day of automation.
DEFAULT_WINDOW = 5
DEFAULT_MAX_SHARE = 0.5


def trend(history, window=DEFAULT_WINDOW, max_share=DEFAULT_MAX_SHARE) -> dict:
    """Judge the last `window` rounds of evidence history.

    Returns {"verdict", "mean_share", "last_share", "rising", "rounds", "detail"} where
    verdict is one of:
      ok          — the recent mean is within budget and not drifting
      drifting    — rising three rounds, but still comfortably inside the budget; it is
                    worth a line in the log, not a red gate
      worsening   — the recent mean is over budget, or it is rising while already past
                    half the budget
      unknown     — there is not enough history to say

The half-budget floor is deliberate: a mean of 17% that happens to rise for three rounds
is a healthy project with a chattier round, and a gate that calls it broken teaches people
to ignore the check.
    """
    rows = [row for row in (history or []) if isinstance(row, dict) and "share" in row]
    rows = [row for row in rows if isinstance(row.get("share"), (int, float))]
    if len(rows) < 3:
        return {
            "verdict": "unknown",
            "mean_share": None,
            "last_share": rows[-1]["share"] if rows else None,
            "rising": False,
            "rounds": len(rows),
            "detail": "fewer than 3 rounds of history: no trend to judge",
        }
    recent = rows[-window:]
    shares = [float(row["share"]) for row in recent]
    mean_share = sum(shares) / len(shares)
    last_share = shares[-1]
    tail = shares[-3:]
    rising = tail[0] < tail[1] < tail[2]
    over = mean_share > max_share
    climbing_inside_budget = rising and mean_share > max_share / 2
    verdict = "worsening" if over or climbing_inside_budget else ("drifting" if rising else "ok")
    if over and rising:
        detail = f"mean {mean_share:.0%} over {max_share:.0%} and rising three rounds"
    elif over:
        detail = f"mean {mean_share:.0%} over {max_share:.0%} across {len(recent)} rounds"
    elif climbing_inside_budget:
        detail = f"rising three rounds ({', '.join(f'{s:.0%}' for s in tail)}) and already over half the budget"
    elif rising:
        detail = f"rising three rounds ({', '.join(f'{s:.0%}' for s in tail)}), still well inside budget"
    else:
        detail = f"mean {mean_share:.0%} within {max_share:.0%} across {len(recent)} rounds"
    return {
        "verdict": verdict,
        "mean_share": round(mean_share, 4),
        "last_share": last_share,
        "rising": rising,
        "rounds": len(recent),
        "detail": detail,
    }


def history_problems(history) -> list:
    """Is the archive still an archive?

    The trend above is only as trustworthy as the file it reads: if a round is appended
    twice, or the tail is rewritten so round numbers go backwards, every verdict computed
    from it is answering a question nobody asked. CI runs this so the shape of the record
    rots loudly instead of quietly.
    """
    rows = history or []
    problems = []
    objects = [row for row in rows if isinstance(row, dict)]
    if len(objects) != len(rows):
        problems.append("history has non-object rows")
    rounds = [row.get("round") for row in objects]
    if any(not isinstance(n, int) or isinstance(n, bool) for n in rounds):
        return problems + ["history has a row without an integer round"]
    if rounds != sorted(rounds):
        problems.append("history rounds are not in ascending order")
    if len(set(rounds)) != len(rounds):
        problems.append("history repeats a round")
    shareless = [row.get("round") for row in objects if not isinstance(row.get("share"), (int, float))]
    if shareless:
        problems.append(f"history rows without a share: {shareless[:3]}")
    return problems


def line(result: dict) -> str:
    """One line for the gate log."""
    share = result.get("mean_share")
    shown = "n/a" if share is None else f"{share:.1%}"
    return f"evidence_trend={result['verdict']} mean_share={shown} rounds={result['rounds']} ({result['detail']})"


def self_test() -> int:
    failures = 0

    def check(name, ok, detail=""):
        nonlocal failures
        print(f"{'PASS' if ok else 'FAIL'} {name}{' — ' + detail if detail else ''}")
        if not ok:
            failures += 1

    check("no history is unknown", trend([])["verdict"] == "unknown")
    check("two rounds are not a trend", trend([{"share": 0.1}, {"share": 0.2}])["verdict"] == "unknown")

    flat_good = [{"share": 0.1}] * 6
    result = trend(flat_good)
    check("a flat, low history is ok", result["verdict"] == "ok", result["detail"])
    check("the window is the recent rows", trend(flat_good + [{"share": 0.9}])["rounds"] == 5)

    flat_bad = [{"share": 0.8}] * 5
    check("a flat, high history is worsening", trend(flat_bad)["verdict"] == "worsening", trend(flat_bad)["detail"])

    # One bad round inside a good window must not turn red: the mean is the guard.
    one_bad = [{"share": 0.1}, {"share": 0.1}, {"share": 0.9}, {"share": 0.1}, {"share": 0.1}]
    check("one spike inside a good window stays ok", trend(one_bad)["verdict"] == "ok", trend(one_bad)["detail"])

    # Rising inside a healthy budget is a note, not a red gate: this is the case that made
    # the first version cry wolf at a 17% mean.
    drifting = [{"share": 0.0}, {"share": 0.05}, {"share": 0.1}, {"share": 0.12}, {"share": 0.33}]
    result = trend(drifting)
    check("rising inside a low budget only drifts", result["verdict"] == "drifting" and result["rising"], result["detail"])
    climbing = [{"share": 0.2}, {"share": 0.2}, {"share": 0.3}, {"share": 0.35}, {"share": 0.4}]
    result = trend(climbing)
    check("rising past half the budget is worsening", result["verdict"] == "worsening", result["detail"])

    rows = [{"share": 0.2}, {"share": "x"}, {"share": None}, {"share": 0.3}, {"share": 0.4}, {"share": 0.5}]
    check("non-numbers are ignored", trend(rows)["rounds"] == 4, str(trend(rows)))
    check("the line names the verdict", "evidence_trend=ok" in line(trend(flat_good)))

    good = [{"round": 1, "share": 0.1}, {"round": 2, "share": 0.1}]
    check("a climbing archive is clean", history_problems(good) == [], str(history_problems(good)))
    backwards = [{"round": 2, "share": 0.1}, {"round": 1, "share": 0.1}]
    check("a backwards archive is named", any("ascending" in p for p in history_problems(backwards)), str(history_problems(backwards)))
    twice = [{"round": 1, "share": 0.1}, {"round": 1, "share": 0.2}]
    check("a repeated round is named", any("repeats" in p for p in history_problems(twice)), str(history_problems(twice)))
    check("a row without a share is named", history_problems([{"round": 1}]), str(history_problems([{"round": 1}])))
    check("an empty archive has no problems", history_problems([]) == [])
    print(f"evidence_self_test_failures={failures}")
    return failures


if __name__ == "__main__":
    if "--self-test" in sys.argv:
        raise SystemExit(1 if self_test() else 0)
    print(json.dumps(trend(json.load(open(sys.argv[1])) if len(sys.argv) > 1 else []), ensure_ascii=False, indent=2))
