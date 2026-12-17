#!/usr/bin/env python3
"""Numbers copied into prose must equal the one place they come from.

This week the same number went stale in two documents four times. The shape is always the
same: one fact changes, the copies do not. So each living number names its source here, and
a mismatch fails the gate instead of waiting for a reader to notice.

Sources checked:
  - rule count  -> the row count of the table under «失败消息的写法» in docs/BUG_CLASSES.md
  - open paths  -> docs/WRITE_TARGETS.md 的状态列 (no ⏳/未接 while the summary says none)
The English-debt count is gone on purpose: the allowlist reached zero and was deleted on
2026-12-17, so there is no longer a number to copy.

    python3 scripts/check_doc_counts.py
    python3 scripts/check_doc_counts.py --self-test
"""

import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
BUG_CLASSES = ROOT / "docs/BUG_CLASSES.md"
RULES = ROOT / "docs/MESSAGE_AND_WRITE_RULES.md"
WRITE_TARGETS = ROOT / "docs/WRITE_TARGETS.md"

CHINESE = {"三": 3, "四": 4, "五": 5, "六": 6, "七": 7, "八": 8, "九": 9}
def rule_rows(text: str) -> int:
    section = text.split("## 附：失败消息的写法", 1)
    body = section[1] if len(section) > 1 else ""
    body = body.split("\n## ", 1)[0]
    return len(re.findall(r"^\| \*\*\d+\.", body, re.M))


def rule_claims(text: str) -> list[tuple[int, str]]:
    out = []
    for match in re.finditer(r"我们已经这样做的([三四五六七八九])条", text):
        out.append((CHINESE[match.group(1)], match.group(0)))
    for match in re.finditer(r"^\*\*([三四五六七八九])条的共同点\*\*", text, re.M):
        out.append((CHINESE[match.group(1)], match.group(0)))
    return out


def problems(files: dict[str, str], rows: int) -> list[str]:
    out = []
    for name, text in files.items():
        if "BUG_CLASSES" in name:
            for claimed, phrase in rule_claims(text):
                if claimed != rows:
                    out.append(f"{name}: 「{phrase}」写 {claimed}，表格实际 {rows} 行")
        if "WRITE_TARGETS" in name and "已没有已知的开口" in text:
            for line in text.splitlines():
                if line.startswith("| `") and ("⏳" in line or "未接" in line):
                    out.append(f"{name}: 总结说没有开口，但这一行还没关：{line[:70]}")
    return out


def self_test() -> int:
    rows = 5
    base = {"docs/BUG_CLASSES.md": "## 附：失败消息的写法（我们已经这样做的五条）"}
    assert not problems(base, rows)
    rules_bad = {"docs/BUG_CLASSES.md": "## 附：失败消息的写法（我们已经这样做的六条）"}
    assert problems(rules_bad, rows), "a stale rule count must fail"
    targets_bad = {"docs/WRITE_TARGETS.md": "> 一句话：已没有已知的开口\n| `split` | x | 未接 |"}
    assert problems(targets_bad, rows), "an open row under 'none open' must fail"
    print("doc_counts_self_test=ok")
    return 0


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        return self_test()
    bug = BUG_CLASSES.read_text(encoding="utf-8")
    rows = rule_rows(bug)
    files = {
        str(p.relative_to(ROOT)): p.read_text(encoding="utf-8")
        for p in (BUG_CLASSES, RULES, WRITE_TARGETS)
        if p.exists()
    }
    broken = problems(files, rows)
    if broken:
        print("doc_counts=broken")
        for line in broken:
            print("  -", line)
        print("  修法：改那份抄来的文档，或先改来源（清单 JSON / 规矩表格行数 / 状态列）")
        return 1
    print(f"doc_counts=ok rules={rows}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
