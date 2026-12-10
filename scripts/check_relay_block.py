#!/usr/bin/env python3
"""The three-line handover at the top of progress.md must stay three lines.

It was written so a session resumed after a long gap can pick up in thirty seconds. Twice now each round prepended another
`- 当前在做什么：` line instead of replacing the block, and the "read three lines" section grew to sixteen — which is worse than
nothing, because the top of the file is the one place a resumed session actually reads.

    python3 scripts/check_relay_block.py
    python3 scripts/check_relay_block.py --self-test
"""

import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
PROGRESS = ROOT / "progress.md"
HEADING = "## 夜间接力（每轮开工先读这三行）"
FIELDS = ("- 当前在做什么：", "- 已经做完、待验证的：", "- 明天第一件事：")


def problems(text: str) -> list[str]:
    lines = text.splitlines()
    if HEADING not in lines:
        return [f"progress.md 顶部缺少「{HEADING}」"]
    start = lines.index(HEADING)
    body = []
    for line in lines[start + 1 :]:
        if line.startswith("## "):
            break
        if line.strip() == "":
            continue
        body.append(line)
    out = []
    counted = [line for line in body if line.startswith("- ")]
    if len(counted) > len(FIELDS):
        out.append(f"接力块有 {len(counted)} 行（应为 {len(FIELDS)}）——每轮应替换，不是追加")
    for field in FIELDS:
        hits = [line for line in counted if line.startswith(field)]
        if len(hits) == 0:
            out.append(f"缺少「{field}」这一行")
        elif len(hits) > 1:
            out.append(f"「{field}」出现了 {len(hits)} 次")
        elif len(hits[0]) < len(field) + 8:
            out.append(f"「{field}」太短，恢复时看不出在做什么")
    if lines.count(HEADING) > 1:
        out.append(f"「{HEADING}」出现了 {lines.count(HEADING)} 次")
    return out


def self_test() -> int:
    good = "\n".join([HEADING, *[f"{f}写清楚这件事的下一步" for f in FIELDS], "", "## Round 1"])
    assert problems(good) == [], problems(good)
    doubled = "\n".join([HEADING, *[f"{f}一" for f in FIELDS], f"{FIELDS[0]}二", f"{FIELDS[0]}三"])
    assert any("追加" in reason for reason in problems(doubled)), problems(doubled)
    missing = "\n".join([HEADING, FIELDS[0] + "只有一行"])
    assert any("缺少" in reason for reason in problems(missing))
    short = "\n".join([HEADING, *FIELDS])
    assert any("太短" in reason for reason in problems(short))
    print("relay_block_self_test=ok")
    return 0


def main() -> int:
    if "--self-test" in sys.argv:
        return self_test()
    found = problems(PROGRESS.read_text(encoding="utf-8"))
    if found:
        print("\n".join(found))
        print("relay_block=dirty")
        return 1
    print("relay_block=ok")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
