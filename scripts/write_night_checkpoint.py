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

import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PROGRESS = os.path.join(ROOT, "progress.md")
TARGET = os.path.join(ROOT, "docs", "NIGHT_CHECKPOINT.md")

ITEM_OPEN = re.compile(r"^- \[ \] (区 \S+.*)$")
ITEM_PARTIAL = re.compile(r"^- \[~\] (区 \S+.*)$")
ROUND = re.compile(r"^Round (\d+)（(.+?)）[：:]?\s*$")


def item_title(line: str) -> str:
    """`区 GX 排序视图…（结构：…）：…` → `区 GX 排序视图…`"""
    head = line.split("（", 1)[0].strip()
    return head


def summarize(text: str, rounds_wanted: int = 3) -> dict:
    """The parts of progress.md the checkpoint needs. Pure, so --self-test can check it."""
    open_items: list[str] = []
    partial_items: list[str] = []
    rounds: list[tuple[int, str]] = []
    for line in text.splitlines():
        stripped = line.strip()
        if ITEM_OPEN.match(stripped):
            open_items.append(item_title(ITEM_OPEN.match(stripped).group(1)))
        elif ITEM_PARTIAL.match(stripped):
            partial_items.append(item_title(ITEM_PARTIAL.match(stripped).group(1)))
        else:
            found = ROUND.match(stripped)
            if found:
                rounds.append((int(found.group(1)), found.group(2).strip()))
    rounds.sort(reverse=True)
    return {
        "open": open_items,
        "partial": partial_items,
        "rounds": rounds[:rounds_wanted],
        "latest_round": rounds[0][0] if rounds else 0,
    }


def git(*args: str) -> str:
    try:
        out = subprocess.run(
            ["git", "-C", ROOT, *args], capture_output=True, text=True, check=False
        )
    except OSError:
        return ""
    return out.stdout.strip() if out.returncode == 0 else ""


def render(summary: dict, commits: list[str], ahead: int, dirty: bool, stamp: str) -> str:
    lines = [
        f"# csvx 夜间检查点（{stamp}）",
        "",
        "本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。",
        "",
        "## 最近几轮（progress.md 记录）",
        "",
    ]
    if summary["rounds"]:
        for number, title in summary["rounds"]:
            lines.append(f"- **Round {number}**：{title}")
    else:
        lines.append("- （progress.md 里还没有 Round 记录）")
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
            "  细节……",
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
    check("rounds are newest first", [n for n, _ in summary["rounds"]] == [1465, 1464])
    check("titles drop the parenthetical", summary["open"][0] == "区 GX 排序视图的精确文件行号", summary["open"][0])
    body = render(summary, ["abc123 a commit"], 7, True, "2026-12-02")
    check("the report names the unpushed count", "**7**" in body)
    check("the report says the tree is dirty", "有未提交改动" in body)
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
    commits = git("log", "--oneline", "-8").splitlines()
    status = git("status", "--porcelain")
    dirty = status != ""
    ahead_text = git("rev-list", "--count", "@{upstream}..HEAD") or "0"
    ahead = int(ahead_text) if ahead_text.isdigit() else 0
    stamp = subprocess.run(
        ["date", "+%Y-%m-%d %H:%M"], capture_output=True, text=True, check=False
    ).stdout.strip() or "unknown"
    body = render(summary, commits, ahead, dirty, stamp)
    if "--print" in sys.argv:
        print(body)
        return 0
    with open(TARGET, "w", encoding="utf-8") as handle:
        handle.write(body)
    print(f"wrote {TARGET}: rounds={len(summary['rounds'])} open={len(summary['open'])} ahead={ahead}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
