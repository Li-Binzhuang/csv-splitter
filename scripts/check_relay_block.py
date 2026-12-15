#!/usr/bin/env python3
"""The three-line handover at the top of progress.md must stay three lines.

It was written so a session resumed after a long gap can pick up in thirty seconds. Twice now each round prepended another
`- 当前在做什么：` line instead of replacing the block, and the "read three lines" section grew to sixteen — which is worse than
nothing, because the top of the file is the one place a resumed session actually reads.

    python3 scripts/check_relay_block.py
    python3 scripts/check_relay_block.py --self-test
"""

import datetime
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
PROGRESS = ROOT / "progress.md"
HEADING = "## 夜间接力（每轮开工先读这三行）"
FIELDS = ("- 当前在做什么：", "- 已经做完、待验证的：", "- 明天第一件事：")


def problems(text: str) -> list[str]:
    lines = text.splitlines()
    if HEADING not in lines:
        return [f"progress.md 缺少「{HEADING}」"]
    # 它必须真的在**第 1 行**：12-15 实测——块本身是新的、格式也对，但它漂到了第 48 行，
    # 前面压着一段 8 小时前的「下一步第一件事：O47（早就做完了）」，于是「读三行」的人读到的全是旧事。
    first_content = next((line for line in lines if line.strip() != ""), "")
    if first_content != HEADING:
        return [f"「{HEADING}」不在第 1 行（现在是「{first_content[:24]}…」）——它漂到下面就等于没人读"]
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


def date_anchors(now: datetime.date | None = None) -> tuple[str, str]:
    """块里必须出现的两个日期写法：`2026-12-15` 与 `12-15`。"""
    now = now or datetime.date.today()
    return now.strftime("%Y-%m-%d"), now.strftime("%m-%d")


def stale(text: str, now: datetime.date | None = None) -> list[str]:
    """只查「三行在不在」挡不住陈旧：12-15 实测块是新的、格式也全对，却压着一块八小时前的旧叙述。
    所以要求**块里带上今天的日期**——换天没更新，这里就红，而不是等人想起来。"""
    full, short = date_anchors(now)
    block = []
    started = False
    for line in text.splitlines():
        if line.startswith(HEADING):
            started = True
            continue
        if started:
            if line.startswith("## "):
                break
            if line.startswith("- "):
                block.append(line)
    body = "\n".join(block)
    if full in body or short in body:
        return []
    return [f"接力块里没有今天的日期（{full} 或 {short}）——它很可能还是上一次写的"]


def self_test() -> int:
    full, short = date_anchors(datetime.date(2026, 12, 15))
    good = "\n".join([HEADING, *[f"{f}写清楚这件事的下一步（{short}）" for f in FIELDS], "", "## Round 1"])
    assert problems(good) == [], problems(good)
    assert stale(good, datetime.date(2026, 12, 15)) == []
    # 换一天没更新：必须红。
    assert stale(good, datetime.date(2026, 12, 16)), "旧块没被发现"
    assert any("没有今天的日期" in reason for reason in stale(good, datetime.date(2026, 12, 16)))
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
    text = PROGRESS.read_text(encoding="utf-8")
    found = problems(text) + stale(text)
    if found:
        print("\n".join(found))
        print("relay_block=dirty")
        return 1
    print("relay_block=ok")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
