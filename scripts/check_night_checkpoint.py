#!/usr/bin/env python3
"""Is docs/NIGHT_CHECKPOINT.md still describing the current roadmap?

The file is generated (`scripts/write_night_checkpoint.py`), but nothing forces anyone to
run the generator: an old checkpoint quietly claims the project is where it was days ago.
This is the stage that catches it — the newest round in progress.md must be the newest
round in the checkpoint, and every unfinished roadmap item must be listed.

    python3 scripts/check_night_checkpoint.py            # human line + exit code
    python3 scripts/check_night_checkpoint.py --json     # machine answer
    python3 scripts/check_night_checkpoint.py --self-test

Exit status: 0 = the checkpoint is current, 1 = it is stale (run the generator).
"""

import json
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "scripts", "lib"))
PROGRESS = os.path.join(ROOT, "progress.md")
CHECKPOINT = os.path.join(ROOT, "docs", "NIGHT_CHECKPOINT.md")
HISTORY = os.path.join(ROOT, "docs", "NIGHT_EVIDENCE.json")

# progress.md writes `Round 1468（…）`, the checkpoint writes `- **Round 1468**：…`;
# both are round markers and the guard must read either.
ROUND = re.compile(r"^(?:- \*\*)?Round (\d+)[（*]")
OPEN = re.compile(r"^- \[([ ~])\] (区 \S+.*)$")


def latest_round(text: str) -> int:
    best = 0
    for line in text.splitlines():
        found = ROUND.match(line.strip())
        if found:
            best = max(best, int(found.group(1)))
    return best


def unfinished(text: str) -> list[str]:
    """Roadmap entries with an empty or partial box, as `区 XX …` titles."""
    titles: list[str] = []
    for line in text.splitlines():
        found = OPEN.match(line.strip())
        if not found:
            continue
        title = found.group(2).split("（", 1)[0].strip()
        if title not in titles:
            titles.append(title)
    return titles


EVIDENCE_LINE = re.compile(r"^\s+- 证据(（待核）)?：(.*)$")


def rounds_without_evidence(checkpoint: str, named_only: bool = False) -> list[int]:
    """Rounds listed with no evidence line at all, or (named_only) none that names a test.

    A "待核" line still counts as *something* to look at; a line that names the test can be
    reproduced. The first list must be empty, the second must keep at least one entry.
    """
    missing: list[int] = []
    current: int | None = None
    seen = False
    for line in checkpoint.splitlines() + ["## end"]:
        found = re.match(r"^- \*\*Round (\d+)\*\*", line.strip())
        if found:
            if current is not None and not seen:
                missing.append(current)
            current = int(found.group(1))
            seen = False
            continue
        evidence = EVIDENCE_LINE.match(line)
        if evidence and current is not None:
            pending = evidence.group(1) is not None
            if not (named_only and pending):
                seen = True
        elif line.startswith("- ") and current is not None and not evidence:
            if current is not None and not seen:
                missing.append(current)
            current = None
    return missing


COUNT_LINE = re.compile(r"^证据计数：可核查 (\d+) 条 / 待核 (\d+) 条$", re.MULTILINE)


def evidence_ratio(checkpoint: str) -> tuple[int, int] | None:
    """(named, pending) as the checkpoint states them at the top, when it says so."""
    found = COUNT_LINE.search(checkpoint)
    return (int(found.group(1)), int(found.group(2))) if found else None


# Above this share of "待核" lines the evidence stops being a record and becomes a rumour.
MAX_PENDING_SHARE = 0.5


def stale_reasons(
    progress: str,
    checkpoint: str,
    history: list | None = None,
    history_error: str | None = None,
) -> list[str]:
    """What the checkpoint is missing. Pure, so --self-test can check it."""
    reasons: list[str] = []
    newest = latest_round(progress)
    if newest == 0:
        return ["progress.md carries no Round line"]
    if latest_round(checkpoint) != newest:
        reasons.append(
            f"checkpoint shows round {latest_round(checkpoint)} but progress.md is at {newest}"
        )
    for number in rounds_without_evidence(checkpoint):
        reasons.append(f"round {number} is listed without evidence")
    for number in rounds_without_evidence(checkpoint, named_only=True):
        reasons.append(f"round {number} has only unverified numbers (nothing names a test)")
    counts = evidence_ratio(checkpoint)
    if counts:
        named, pending = counts
        if named + pending > 0 and pending / (named + pending) > MAX_PENDING_SHARE:
            reasons.append(
                f"most evidence is unverified: {pending} of {named + pending} lines name no test"
            )
    # The trend is only honest if the history was written together with the checkpoint.
    # A caller that does not pass history gets the file read from disk.
    if history is None and history_error is None:
        try:
            with open(HISTORY, encoding="utf-8") as handle:
                history = json.load(handle)
        except (OSError, ValueError):
            history_error = "evidence history is missing or unreadable"
    if history_error:
        reasons.append(history_error)
    elif isinstance(history, list) and history:
        if int(history[-1].get("round", -1)) != latest_round(checkpoint):
            reasons.append(f"evidence history is behind: last entry is round {history[-1].get('round')}")
    for title in unfinished(progress):
        # The checkpoint lists titles the same way; a missing one means the reader would
        # never learn that item is still open.
        head = title.split(" 区 ", 1)[-1][:18]
        if head and head not in checkpoint:
            reasons.append(f"unfinished item not listed: {title}")
    return reasons


def self_test() -> int:
    progress = "\n".join(
        [
            "Round 1468（区 GX 排序行号，feat, accepted）：",
            "- [ ] 区 HD 排序视图写入落点的端到端断言（结构：验收覆盖）：…",
            "- [~] 区 GR 手动拖拽（结构：交互）：…",
            "- [x] 区 GX 排序视图的精确文件行号（结构：后端能力）：…",
        ]
    )
    good = "\n".join(
        [
            "## 最近几轮（progress.md 记录）",
            "- **Round 1468**：区 GX 排序行号",
            "  - 证据：serve 200/200 通过",
            "",
            "证据计数：可核查 1 条 / 待核 0 条",
            "## 未完成",
            "- [ ] 区 HD 排序视图写入落点的端到端断言",
            "- [~] 区 GR 手动拖拽（部分）",
        ]
    )
    stale_round = good.replace("Round 1468", "Round 1460")
    missing_item = "\n".join(line for line in good.splitlines() if "区 GR" not in line)

    no_evidence = "\n".join(
        line for line in good.splitlines() if not line.strip().startswith("- 证据：")
    )
    cases = [
        ("current checkpoint", progress, good, 0),
        ("round without evidence", progress, no_evidence, 1),
        ("round with only a bare number", progress, good.replace("- 证据：serve 200/200 通过", "- 证据（待核）：耗时 1172 ms"), 1),
        (
            "mostly unverified evidence",
            progress,
            good.replace("证据计数：可核查 1 条 / 待核 0 条", "证据计数：可核查 1 条 / 待核 3 条"),
            1,
        ),
        ("older round", progress, stale_round, 1),
        ("missing open item", progress, missing_item, 1),
        ("empty progress", "", good, 1),
    ]
    failures = 0

    def report(name: str, ok: bool, detail: str = "") -> None:
        nonlocal failures
        print(f"{'PASS' if ok else 'FAIL'} {name}{' — ' + detail if detail else ''}")
        failures += 0 if ok else 1

    for name, prog, check, expected in cases:
        reasons = stale_reasons(prog, check, history=[])
        ok = (len(reasons) == 0) == (expected == 0)
        print(f"{'PASS' if ok else 'FAIL'} {name} → {len(reasons)} reason(s)")
        for reason in reasons:
            print(f"    · {reason}")
        failures += 0 if ok else 1

    behind = stale_reasons(progress, good, history=[{"round": 1460, "named": 1, "pending": 0}])
    report(
        "history behind the checkpoint is reported",
        any("evidence history is behind" in reason for reason in behind),
        str(behind),
    )
    missing = stale_reasons(progress, good, history_error="evidence history is missing or unreadable")
    report(
        "a missing history is reported",
        any("missing" in reason for reason in missing),
        str(missing),
    )

    found = unfinished(progress)
    ok = found == ["区 HD 排序视图写入落点的端到端断言", "区 GR 手动拖拽"]
    print(f"{'PASS' if ok else 'FAIL'} unfinished items are collected · {found}")
    failures += 0 if ok else 1
    print(f"night_checkpoint_guard_self_test_failures={failures}")
    return 0 if failures == 0 else 1


def read(path: str) -> str:
    try:
        with open(path, encoding="utf-8") as handle:
            return handle.read()
    except OSError:
        return ""


def main() -> int:
    if "--self-test" in sys.argv:
        return self_test()
    reasons = stale_reasons(read(PROGRESS), read(CHECKPOINT))
    answer = {
        "progress_round": latest_round(read(PROGRESS)),
        "checkpoint_round": latest_round(read(CHECKPOINT)),
        "stale": bool(reasons),
        "reasons": reasons,
        "fix": "python3 scripts/write_night_checkpoint.py",
    }
    # A current checkpoint can still describe a project whose evidence is thinning: the
    # trend over the last few rounds is the part a single round cannot show.
    try:
        from evidence import history_problems, line as trend_line, trend

        history = json.load(open(HISTORY, encoding="utf-8"))
        evidence = trend(history)
        answer["evidence"] = evidence
        if evidence["verdict"] == "worsening":
            reasons = list(reasons) + [f"证据在变薄：{evidence['detail']}"]
            answer["stale"] = True
            answer["reasons"] = reasons
        # The trend is only meaningful if the archive still climbs: CI reads this file
        # from the checkout, so a rewritten tail would argue from a history it invented.
        broken = history_problems(history)
        if broken:
            reasons = list(reasons) + [f"证据历史不可信：{problem}" for problem in broken]
            answer["stale"] = True
            answer["reasons"] = reasons
    except Exception as problem:  # a missing or unreadable history is not a gate failure
        answer["evidence"] = {"verdict": "unknown", "detail": f"history unreadable: {problem}"}
        trend_line = None

    if "--json" in sys.argv:
        print(json.dumps(answer, ensure_ascii=False))
    else:
        if reasons:
            print("night_checkpoint=stale")
            for reason in reasons:
                print(f"  - {reason}")
            print(f"  fix: {answer['fix']}")
        else:
            print(
                f"night_checkpoint=current round={answer['progress_round']} open={len(unfinished(read(PROGRESS)))}"
            )
        if trend_line is not None:
            print(trend_line(answer["evidence"]))
    return 1 if reasons else 0


if __name__ == "__main__":
    raise SystemExit(main())
