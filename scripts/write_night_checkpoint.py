#!/usr/bin/env python3
"""Regenerate docs/NIGHT_CHECKPOINT.md from what actually happened.

The file used to be typed by hand and drifted (its last snapshot was 2026-11-26 while
the roadmap moved 40+ rounds). Everything here is read from progress.md and git, so the
summary cannot claim work that is not recorded.

    python3 scripts/write_night_checkpoint.py            # rewrite docs/NIGHT_CHECKPOINT.md
    python3 scripts/write_night_checkpoint.py --print    # show it, write nothing
    python3 scripts/write_night_checkpoint.py --self-test  # parser checks on a fixture

Read-only apart from the one file it owns.
"""

import json
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PROGRESS = os.path.join(ROOT, "progress.md")
TARGET = os.path.join(ROOT, "docs", "NIGHT_CHECKPOINT.md")
# The counts alone say nothing about direction: a snapshot of "2 pending" looks the same
# whether it used to be 0 or 9. Keep a short history so the trend is visible.
HISTORY = os.path.join(ROOT, "docs", "NIGHT_EVIDENCE.json")
HISTORY_LIMIT = 30

ITEM_OPEN = re.compile(r"^- \[ \] (区 \S+.*)$")
ITEM_PARTIAL = re.compile(r"^- \[~\] (区 \S+.*)$")
ROUND = re.compile(r"^Round (\d+)（(.+?)）[：:]?\s*$")


def item_title(line: str) -> str:
    """`区 GX 排序视图…（结构：…）：…` → `区 GX 排序视图…`"""
    head = line.split("（", 1)[0].strip()
    return head


# A number counts as evidence only when it is attached to something checkable: a test
# count, a measured duration, a percentage, a PASS line. "完成了" alone is a claim.
EVIDENCE = re.compile(
    r"(\d+\s*/\s*\d+|\d+(?:\.\d+)?\s*(?:ms|s|%|MB|KB|GB)|\d+\s*(?:条|个|项|轮|行|像素|秒|毫秒|分钟|次|对|倍)|"
    r"PASS|passed|rowIds|tests?\b|\d+\s*PASS)",
    re.IGNORECASE,
)


# A number is only checkable when it says *what* it measured: a test name, a script path,
# a case identifier. "1172 ms" alone cannot be reproduced; "`a_sorted_view_…` 通过" can.
NAMED = re.compile(
    r"(?:`[^`]*(?:test|tests|check_|bench_|e2e|\.rs|\.mjs|\.py)[^`]*`)"  # a quoted test/script
    r"|(?:[a-z0-9_]{12,})"  # a long snake_case identifier
    r"|(?:\b\w+\.(?:rs|mjs|py|sh)\b)"  # a file name
    r"|(?:\b[a-z_]+::[a-z_]+)"  # a rust test path
)


def evidence_kind(snippet: str) -> str:
    """`named` when the snippet names what it measured, else `number`."""
    return "named" if NAMED.search(snippet) else "number"


def evidence_lines(body: list[str], limit: int = 3) -> list[str]:
    """Sentences inside one round's body that carry a checkable number."""
    # Named evidence wins: a sentence that says *what* it measured is worth more than one
    # that only reports a number, and the reader should see the checkable ones first.
    named: list[str] = []
    bare: list[str] = []
    for raw in body:
        text = raw.strip()
        if not text or text.startswith("```"):
            continue
        # A round body is prose; split on the Chinese full stop so one long paragraph can
        # still contribute the sentence with the number. Semicolons are *not* split points:
        # `……；check_night_checkpoint.py --self-test` used to become a clause with no
        # `scripts/` in it, and the docs guard then read the flag as a missing CLI option.
        for sentence in re.split(r"[。]", text):
            sentence = sentence.strip(" 　-·")
            if len(sentence) < 6 or not EVIDENCE.search(sentence):
                continue
            trimmed = sentence[:200].rstrip("，,、：: 　")
            if len(sentence) > 200:
                trimmed += "…"
            if not trimmed:
                continue
            bucket = named if evidence_kind(trimmed) == "named" else bare
            if trimmed not in bucket:
                bucket.append(trimmed)
    picked = named[:limit]
    for snippet in bare:
        if len(picked) >= limit:
            break
        if snippet not in picked:
            picked.append(snippet)
    return picked


def summarize(text: str, rounds_wanted: int = 3) -> dict:
    """The parts of progress.md the checkpoint needs. Pure, so --self-test can check it."""
    open_items: list[str] = []
    partial_items: list[str] = []
    rounds: list[tuple[int, str]] = []
    bodies: dict[int, list[str]] = {}
    current: int | None = None
    for line in text.splitlines():
        stripped = line.strip()
        found = ROUND.match(stripped)
        if found:
            current = int(found.group(1))
            rounds.append((current, found.group(2).strip()))
            bodies[current] = []
            continue
        if stripped.startswith("- ["):
            # Roadmap items close a round body: they are not evidence for the round above.
            current = None
            if ITEM_OPEN.match(stripped):
                open_items.append(item_title(ITEM_OPEN.match(stripped).group(1)))
            elif ITEM_PARTIAL.match(stripped):
                partial_items.append(item_title(ITEM_PARTIAL.match(stripped).group(1)))
            continue
        if current is not None:
            bodies[current].append(line)
    rounds.sort(reverse=True)
    top = rounds[:rounds_wanted]
    return {
        "open": open_items,
        "partial": partial_items,
        "rounds": [(number, title, evidence_lines(bodies.get(number, []))) for number, title in top],
        "latest_round": rounds[0][0] if rounds else 0,
    }


def pending_share(named: int, pending: int) -> float:
    total = named + pending
    return pending / total if total else 0.0


def load_history() -> list[dict]:
    try:
        with open(HISTORY, encoding="utf-8") as handle:
            loaded = json.load(handle)
        return loaded if isinstance(loaded, list) else []
    except (OSError, ValueError):
        return []


def remember(history: list[dict], round_number: int, named: int, pending: int, stamp: str) -> list[dict]:
    """One entry per round; re-running the generator updates instead of appending."""
    kept = [entry for entry in history if entry.get("round") != round_number]
    kept.append(
        {
            "round": round_number,
            "named": named,
            "pending": pending,
            "share": round(pending_share(named, pending), 3),
            "at": stamp,
        }
    )
    kept.sort(key=lambda entry: entry.get("round", 0))
    return kept[-HISTORY_LIMIT:]


def trend_line(history: list[dict]) -> str:
    if not history:
        return "证据趋势：还没有历史（本次是第一条）"
    shares = [float(entry.get("share", 0.0)) for entry in history]
    current = shares[-1]
    previous = shares[-2] if len(shares) > 1 else None
    peak = max(shares)
    parts = [f"当前 {current * 100:.0f}%"]
    if previous is not None:
        arrow = "↓" if current < previous else ("↑" if current > previous else "→")
        parts.append(f"上次 {previous * 100:.0f}% {arrow}")
    parts.append(f"近 {len(shares)} 次最高 {peak * 100:.0f}%")
    return "证据趋势：" + "，".join(parts)


def git(*args: str) -> str:
    try:
        out = subprocess.run(
            ["git", "-C", ROOT, *args], capture_output=True, text=True, check=False
        )
    except OSError:
        return ""
    return out.stdout.strip() if out.returncode == 0 else ""


def render(
    summary: dict,
    commits: list[str],
    ahead: int,
    dirty: bool,
    stamp: str,
    trend: str = "",
) -> str:
    lines = [
        f"# csvx 夜间检查点（{stamp}）",
        "",
        "本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。",
        "",
        "## 最近几轮（progress.md 记录）",
        "",
    ]
    named = 0
    pending = 0
    if summary["rounds"]:
        for number, title, evidence in summary["rounds"]:
            lines.append(f"- **Round {number}**：{title}")
            if evidence:
                for snippet in evidence:
                    if evidence_kind(snippet) == "named":
                        named += 1
                        lines.append(f"  - 证据：{snippet}")
                    else:
                        pending += 1
                        lines.append(f"  - 证据（待核）：{snippet}")
            else:
                # Silence would read as "no findings"; say it out loud instead.
                lines.append("  - 证据：无（本轮正文里没有可核查的数字）")
    else:
        lines.append("- （progress.md 里还没有 Round 记录）")
    lines += ["", f"证据计数：可核查 {named} 条 / 待核 {pending} 条"]
    if trend:
        lines.append(trend)
    # A stage that always skips is a stage that covers nothing; say so where it will be read.
    try:
        sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "lib"))
        from gate_skips import line as skip_line

        skipped = skip_line()
        if skipped:
            lines.append(skipped)
    except Exception:
        pass  # the checkpoint must not fail because an optional record is unreadable
    lines += ["", "## 未完成（结构不同的多项）", ""]
    for title in summary["open"]:
        lines.append(f"- [ ] {title}")
    for title in summary["partial"]:
        lines.append(f"- [~] {title}（部分）")
    if not summary["open"] and not summary["partial"]:
        lines.append("- （路线图空了：先补新项再继续）")
    lines += ["", "## 仓库状态", ""]
    lines.append(f"- 未推送提交：**{ahead}**")
    lines.append(f"- 工作区：{'有未提交改动' if dirty else '干净'}")
    if commits:
        lines += ["", "## 最近提交", ""]
        for commit in commits:
            lines.append(f"- `{commit}`")
    lines += [
        "",
        "## 怎么复核",
        "",
        "```bash",
        "python3 scripts/check_write_owner.py --self-test   # 写者互斥规则",
        "bash scripts/check_layout.sh                       # 外壳布局（速度门禁）",
        "cd frontend && npm test                            # 前端纯逻辑",
        "```",
        "",
    ]
    return "\n".join(lines)


def self_test() -> int:
    sample = "\n".join(
        [
            "# csvx 进度",
            "Round 1465（区 HA 行号索引缓存，feat, accepted）：",
            "  实测 1221 ms → 16.7 ms；`row_ids_for_a_filtered_page` 200/200 通过。",
            # A number with no name is "pending", not "named": the fixture needs both so
            # the counting assertion keeps meaning something.
            "  顺带把导出压到 41 ms，体感快了不少。",
            "Round 1464（区 GW 预算门禁，feat, accepted）：",
            "- [x] 区 GW 已完成",
            "- [ ] 区 GX 排序视图的精确文件行号（结构：后端能力）：…",
            "- [ ] 区 FU 夜间检查点摘要（结构：文档自动化）：…",
            "- [~] 区 GR 手动拖拽列宽后的跟随（结构：交互，**部分交付**）：…",
        ]
    )
    summary = summarize(sample)
    failures = 0

    def check(name: str, ok: bool, detail: str = "") -> None:
        nonlocal failures
        print(f"{'PASS' if ok else 'FAIL'} {name}{' — ' + detail if detail else ''}")
        failures += 0 if ok else 1

    check("open items are found", len(summary["open"]) == 2, str(summary["open"]))
    check("partial items are found", len(summary["partial"]) == 1, str(summary["partial"]))
    check("latest round is the highest", summary["latest_round"] == 1465, str(summary["latest_round"]))
    check("rounds are newest first", [entry[0] for entry in summary["rounds"]] == [1465, 1464])
    check("titles drop the parenthetical", summary["open"][0] == "区 GX 排序视图的精确文件行号", summary["open"][0])
    evidence = summary["rounds"][0][2]
    check("evidence is pulled from the round body", len(evidence) >= 1, str(evidence))
    # Semicolons used to be split points, which cut a clause away from the `scripts/` path
    # that made its flag legitimate; the docs guard then read it as an unknown CLI option.
    semicolon_round = [
        "Round 9000（测试, fix, accepted）：",
        "  验收：`scripts/lib/evidence.py --self-test` **9 条 0 失败**；`check_night_checkpoint.py --self-test` **0 failures**。",
    ]
    snippets = summarize("\n".join(semicolon_round))["rounds"][0][2]
    check(
        "a semicolon does not strip the script path from the clause",
        all("--" not in snippet or "scripts/" in snippet for snippet in snippets),
        str(snippets),
    )
    check(
        "Chinese units count as evidence too",
        evidence_kind("`scripts/stress_read_write.py` 40 秒 4012 次写零不一致") == "named",
        str(evidence_kind("`scripts/stress_read_write.py` 40 秒 4012 次写零不一致")),
    )
    check(
        "a named test counts as checkable",
        evidence_kind("`row_ids_for_a_filtered_page` 通过 200/200") == "named",
        str(evidence_kind("`row_ids_for_a_filtered_page` 通过 200/200")),
    )
    check(
        "a bare number is unverified",
        evidence_kind("耗时 1172 ms") == "number",
        str(evidence_kind("耗时 1172 ms")),
    )
    check(
        "a script path counts as checkable",
        evidence_kind("frontend/scripts/check_oldsrv_e2e.mjs 7/7") == "named",
        str(evidence_kind("frontend/scripts/check_oldsrv_e2e.mjs 7/7")),
    )
    bare = evidence_lines(["本轮做完了"])
    check("a bare claim is not evidence", bare == [], str(bare))
    check(
        "a number is evidence",
        len(evidence_lines(["serve 套件 200/200 通过"])) == 1,
        str(evidence_lines(["serve 套件 200/200 通过"])),
    )
    body = render(summary, ["abc123 a commit"], 7, True, "2026-12-02")
    check("the report names the unpushed count", "**7**" in body)
    check(
        "the report counts named and pending evidence",
        "证据计数：可核查 1 条 / 待核 1 条" in body,
        str([line for line in body.splitlines() if line.startswith("证据计数")]),
    )
    check("the report says the tree is dirty", "有未提交改动" in body)
    rising = [{"round": 1, "share": 0.1}, {"round": 2, "share": 0.3}]
    falling = [{"round": 1, "share": 0.5}, {"round": 2, "share": 0.2}]
    check("the trend says which way it moved", "↑" in trend_line(rising), trend_line(rising))
    check("the trend notices an improvement", "↓" in trend_line(falling), trend_line(falling))
    check("one entry is not a trend", "还没有历史" in trend_line([]), trend_line([]))
    kept = remember([{"round": 9, "share": 0.0}], 9, 3, 1, "now")
    check("re-running a round updates its entry", len(kept) == 1 and kept[0]["named"] == 3, str(kept))
    print(f"night_checkpoint_self_test_failures={failures}")
    return 0 if failures == 0 else 1


def main() -> int:
    if "--self-test" in sys.argv:
        return self_test()
    try:
        with open(PROGRESS, encoding="utf-8") as handle:
            text = handle.read()
    except OSError as error:
        print(f"cannot read progress.md: {error}")
        return 1
    summary = summarize(text)
    named = sum(1 for _, _, evidence in summary["rounds"] for snippet in evidence if evidence_kind(snippet) == "named")
    pending = sum(1 for _, _, evidence in summary["rounds"] for snippet in evidence if evidence_kind(snippet) != "named")
    commits = git("log", "--oneline", "-8").splitlines()
    status = git("status", "--porcelain")
    dirty = status != ""
    ahead_text = git("rev-list", "--count", "@{upstream}..HEAD") or "0"
    ahead = int(ahead_text) if ahead_text.isdigit() else 0
    stamp = subprocess.run(
        ["date", "+%Y-%m-%d %H:%M"], capture_output=True, text=True, check=False
    ).stdout.strip() or "unknown"
    # Warn while the author is still here. `check_night_checkpoint.py` refuses a round whose
    # numbers name nothing checkable, and on CI that refusal lands in the first stage, before any
    # compile — a 30-second failure that says "stale" without saying "add a test name".
    silent = [
        (number, title)
        for number, title, evidence in summary["rounds"]
        if evidence and all(evidence_kind(snippet) != "named" for snippet in evidence)
    ]
    for number, title in silent:
        print(
            f"warning: round {number}（{title[:28]}…）只有裸数字，没有点名测试——补一条「测试名 → N passed」",
            file=sys.stderr,
        )
    history = remember(load_history(), summary["latest_round"], named, pending, stamp)
    trend = trend_line(history)
    body = render(summary, commits, ahead, dirty, stamp, trend)
    if "--print" in sys.argv:
        print(body)
        return 0
    with open(HISTORY, "w", encoding="utf-8") as handle:
        json.dump(history, handle, ensure_ascii=False, indent=2)
        handle.write("\n")
    with open(TARGET, "w", encoding="utf-8") as handle:
        handle.write(body)
    print(f"wrote {TARGET}: rounds={len(summary['rounds'])} open={len(summary['open'])} ahead={ahead}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
