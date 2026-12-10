#!/usr/bin/env python3
"""Compare the last gate run's stage durations against the recorded baseline.

`scripts/dev.sh gate` writes `.gate-times.json`; this script says which stages got slower.
Without a comparison a gate that doubled in cost still prints the same cheerful line, and
nobody notices until the loop is unbearable.

    python3 scripts/check_gate_times.py             # report, warn on regressions
    python3 scripts/check_gate_times.py --strict    # exit 1 on a big regression
    python3 scripts/check_gate_times.py --update    # record the current run as baseline
    python3 scripts/check_gate_times.py --self-test # comparison logic, no files needed

A stage is "slower" when it costs more than RATIO × baseline **and** the baseline was at
least MIN_BASELINE seconds: 10 ms → 20 ms is noise, 4 s → 8 s is a regression.

The whole gate also has a wall-clock budget (DEFAULT_BUDGET, or CSVX_GATE_BUDGET_SECONDS).
Over budget the run still passes here — a loaded machine must not turn the gate red — but
it names the stages that make up the cost, because "the gate is slow now" without a name
leaves the next round guessing. `--strict` is what CI calls, and there it is fatal.
"""

import json
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
# Written by `scripts/dev.sh gate` outside the repo: the layout check guards the root.
CURRENT = os.environ.get("CSVX_GATE_TIMES_JSON") or os.path.join(
    os.environ.get("TMPDIR", "/tmp"), "csvx-gate-times.json"
)
BASELINE = os.path.join(ROOT, "docs", "GATE_BASELINE.json")
RATIO = 1.5
MIN_BASELINE = 2.0


def normalize(stages: dict) -> dict:
    """`tests-retry` counts as `tests`: the retry is the same work, run twice.

    Without this, every run that hits the known load flake reports "new stage: tests-retry"
    and the real regression, if any, hides behind it.
    """
    merged = {}
    for name, seconds in stages.items():
        base = name[:-len("-retry")] if name.endswith("-retry") else name
        merged[base] = max(merged.get(base, 0.0), seconds)
    return merged


def structural_changes(current: dict, baseline: dict) -> tuple[list[str], list[str]]:
    """Stages that appeared or disappeared.

    A new stage is not a regression and must not be reported as one: `ui-e2e` arriving
    showed up as "new stage 17.64s", which reads like something got slower. Adding or
    removing a stage is a deliberate act, so it is reported as its own fact with its own
    advice — and the baseline stops being the thing everyone forgets to update.
    """
    added = sorted(set(current) - set(baseline))
    removed = sorted(set(baseline) - set(current))
    return added, removed


def regressions(current: dict, baseline: dict, ratio: float = RATIO, floor: float = MIN_BASELINE) -> list[dict]:
    """Stages that got meaningfully slower. Pure, so --self-test can check it."""
    findings = []
    for name, seconds in sorted(current.items()):
        before = baseline.get(name)
        if before is None:
            continue  # structural, reported separately by structural_changes()
        if before < floor:
            continue  # too fast to judge on a loaded machine
        if seconds > before * ratio:
            findings.append(
                {
                    "stage": name,
                    "baseline": before,
                    "current": seconds,
                    "why": f"{seconds / before:.1f}× slower",
                }
            )
    return findings


DEFAULT_BUDGET = 300.0


def budget_seconds() -> float:
    """The ceiling on the whole gate, overridable for a slower machine or a deliberate raise.

    The gate is the loop the whole day runs inside, so it needs a number the same way
    the test suite has one. 300 s leaves room over the current ~230 s without becoming
    a rule nobody respects.
    """
    raw = os.environ.get("CSVX_GATE_BUDGET_SECONDS")
    if not raw:
        return DEFAULT_BUDGET
    try:
        value = float(raw)
    except ValueError:
        print(f"gate times: CSVX_GATE_BUDGET_SECONDS={raw!r} is not a number, using {DEFAULT_BUDGET}")
        return DEFAULT_BUDGET
    return value if value > 0 else DEFAULT_BUDGET


def budget_report(current: dict, budget: float, baseline: dict | None = None, top: int = 3) -> dict | None:
    """None under budget; otherwise the total and the stages that make up the cost.

    A total over budget without naming anyone leaves the next round guessing which of
    thirty stages grew. Ranking by absolute cost finds the excess: it almost never comes
    from ten 1 s stages, it comes from the two big ones. Growth against the baseline is
    attached when there is one, so "slow today" and "slow because it got slower" are
    different sentences.
    """
    total = sum(current.values())
    if total <= budget:
        return None
    named = []
    for name, seconds in sorted(current.items(), key=lambda item: item[1], reverse=True)[:top]:
        before = baseline.get(name) if baseline else None
        named.append(
            {
                "stage": name,
                "current": seconds,
                "before": before,
                "grew": None if before is None else seconds - before,
            }
        )
    return {"total": total, "budget": budget, "excess": total - budget, "named": named}


def load(path: str) -> dict:
    with open(path, encoding="utf-8") as handle:
        return json.load(handle)


def self_test() -> int:
    base = {"fast": 0.2, "tests": 116.0, "build": 4.0}
    cases = [
        ("no change", {"fast": 0.2, "tests": 116.0, "build": 4.0}, 0),
        ("a fast stage doubling is noise", {"fast": 0.4}, 0),
        ("tests doubling is a regression", {"tests": 240.0}, 1),
        ("a new stage is not a slowdown", {"tests": 116.0, "shiny": 1.0}, 0),
        ("slightly slower is fine", {"tests": 150.0}, 0),
    ]
    failures = 0
    for name, current, expected in cases:
        found = regressions(current, base)
        ok = len(found) == expected
        print(f"{'PASS' if ok else 'FAIL'} {name} → {len(found)} finding(s) {found if found else ''}")
        failures += 0 if ok else 1
    merged = normalize({"tests": 111.0, "tests-retry": 115.8})
    ok = merged == {"tests": 115.8}
    print(f"{'PASS' if ok else 'FAIL'} a retry is counted once, at its slower time · {merged}")
    failures += 0 if ok else 1
    added, removed = structural_changes({"tests": 100.0, "shiny": 2.0}, {"tests": 100.0, "old": 3.0})
    ok = added == ["shiny"] and removed == ["old"]
    print(f"{'PASS' if ok else 'FAIL'} stage set changes are reported separately · +{added} -{removed}")
    failures += 0 if ok else 1
    check_kind = regressions({"shiny": 2.0}, {"tests": 100.0})
    print(f"{'PASS' if check_kind == [] else 'FAIL'} a new stage is not a slowdown · {check_kind}")
    failures += 0 if check_kind == [] else 1
    under = budget_report({"tests": 116.0, "build": 4.0}, 300.0, base)
    print(f"{'PASS' if under is None else 'FAIL'} under budget says nothing · {under}")
    failures += 0 if under is None else 1
    over = budget_report({"tests": 250.0, "build": 30.0, "lint": 30.0, "fmt": 2.0, "shiny": 1.0}, 300.0, base)
    ok = over is not None and [item["stage"] for item in over["named"]] == ["tests", "build", "lint"]
    print(f"{'PASS' if ok else 'FAIL'} over budget names the expensive stages · {[i['stage'] for i in (over or {'named': []})['named']]}")
    failures += 0 if ok else 1
    ok = over is not None and over["named"][0]["grew"] == 134.0 and over["named"][1]["before"] == 4.0
    print(f"{'PASS' if ok else 'FAIL'} growth is attributed against the baseline · {(over or {}).get('named', [{}])[0]}")
    failures += 0 if ok else 1
    ok = over is not None and round(over["excess"], 1) == 13.0
    print(f"{'PASS' if ok else 'FAIL'} the excess is the total minus the budget · {(over or {}).get('excess')}")
    failures += 0 if ok else 1
    os.environ["CSVX_GATE_BUDGET_SECONDS"] = "120"
    overridden = budget_seconds()
    del os.environ["CSVX_GATE_BUDGET_SECONDS"]
    os.environ["CSVX_GATE_BUDGET_SECONDS"] = "not-a-number"
    garbage = budget_seconds()
    del os.environ["CSVX_GATE_BUDGET_SECONDS"]
    ok = overridden == 120.0 and garbage == DEFAULT_BUDGET
    print(f"{'PASS' if ok else 'FAIL'} the budget is overridable and garbage falls back · {overridden}/{garbage}")
    failures += 0 if ok else 1
    print(f"gate_times_self_test_failures={failures}")
    return 0 if failures == 0 else 1


def main() -> int:
    if "--self-test" in sys.argv:
        return self_test()
    if not os.path.exists(CURRENT):
        print(f"gate times: no timings at {CURRENT} (run `bash scripts/dev.sh gate` first)")
        return 0
    current = normalize(load(CURRENT)["stages"])
    if "--update" in sys.argv:
        # Merge, not replace: a stage skipped on this run (no Chrome, no release build)
        # must not silently lose its baseline.
        previous = load(BASELINE).get("stages", {}) if os.path.exists(BASELINE) else {}
        merged = dict(previous)
        merged.update(current)
        payload = {
            "note": "Gate stage durations on this machine. Regenerate with scripts/check_gate_times.py --update.",
            "captured": load(CURRENT).get("captured", "unknown"),
            "stages": merged,
        }
        with open(BASELINE, "w", encoding="utf-8") as handle:
            json.dump(payload, handle, indent=2, ensure_ascii=False)
            handle.write("\n")
        print(f"gate times: baseline updated with {len(current)} stages")
        return 0
    if not os.path.exists(BASELINE):
        print("gate times: no baseline yet (run with --update after a clean gate)")
        return 0
    baseline = load(BASELINE).get("stages", {})
    findings = regressions(current, baseline)
    added, removed = structural_changes(current, baseline)
    total = sum(current.values())
    budget = budget_seconds()
    over = budget_report(current, budget, baseline)
    if not findings and not added and not removed and not over:
        print(f"gate_times=ok stages={len(current)} total={total:.1f}s budget={budget:.1f}s")
        return 0

    print(f"gate_times=changed stages={len(current)} slowdowns={len(findings)} added={len(added)} removed={len(removed)}")
    for item in findings:
        print(f"  slower: {item['stage']}: {item['baseline']:.2f}s → {item['current']:.2f}s ({item['why']})")
    for name in added:
        print(f"  added:  {name} ({current[name]:.2f}s)")
    for name in removed:
        print(f"  gone:   {name} (was {baseline[name]:.2f}s)")
    if over:
        print(
            f"  over budget: total {over['total']:.1f}s > {over['budget']:.1f}s by {over['excess']:.1f}s; the cost sits in:"
        )
        for item in over["named"]:
            grew = "" if item["grew"] is None else f" ({item['grew']:+.1f}s vs baseline)"
            print(f"    {item['stage']}: {item['current']:.2f}s{grew}")
        print("  to spend it on purpose, record it: CSVX_GATE_BUDGET_SECONDS=<seconds>")
    if added or removed:
        print("  the stage set changed on purpose; record it with:")
        print("    python3 scripts/check_gate_times.py --update   # keeps stages this run did not touch")
    # Over budget is advice in a normal run (a loaded machine must not turn the gate red),
    # but --strict is what CI calls, and there it is a failure.
    if "--strict" in sys.argv and (findings or added or removed or over):
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
