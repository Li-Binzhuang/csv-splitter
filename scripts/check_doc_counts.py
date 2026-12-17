#!/usr/bin/env python3
"""Numbers copied into prose must equal the one place they come from.

This week the same number went stale in two documents four times. The shape is always the
same: one fact changes, the copies do not. So each living number names its source here, and
a mismatch fails the gate instead of waiting for a reader to notice.

Sources checked:
  - debt count  -> docs/MESSAGE_RULES_ALLOWLIST.json (len of `english`)
  - rule count  -> the row count of the table under «失败消息的写法» in docs/BUG_CLASSES.md
  - open paths  -> docs/WRITE_TARGETS.md 的状态列 (no ⏳/未接 while the summary says none)

    python3 scripts/check_doc_counts.py
    python3 scripts/check_doc_counts.py --self-test
"""

import json
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
ALLOWLIST = ROOT / "docs/MESSAGE_RULES_ALLOWLIST.json"
DEBT = ROOT / "docs/MESSAGE_RULES_DEBT.md"
BUG_CLASSES = ROOT / "docs/BUG_CLASSES.md"
RULES = ROOT / "docs/MESSAGE_AND_WRITE_RULES.md"
WRITE_TARGETS = ROOT / "docs/WRITE_TARGETS.md"

CHINESE = {"三": 3, "四": 4, "五": 5, "六": 6, "七": 7, "八": 8, "九": 9}
DEBT_PATTERNS = [
    re.compile(r"允许清单里的\s*(\d+)\s*条"),
    re.compile(r"这\s*(\d+)\s*条各自"),
    re.compile(r"清单里\s*(\d+)\s*条已承认"),
    re.compile(r"当前\s*\*\*(\d+)\s*条\*\*"),
]


def debt_claims(text: str) -> list[tuple[int, str]]:
    out = []
    for pattern in DEBT_PATTERNS:
        for match in pattern.finditer(text):
            out.append((int(match.group(1)), match.group(0)))
    return out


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


def problems(files: dict[str, str], allow: int, rows: int) -> list[str]:
    out = []
    for name, text in files.items():
        if "MESSAGE_RULES" in name or "BUG_CLASSES" in name:
            for claimed, phrase in debt_claims(text):
                if claimed != allow:
                    out.append(f"{name}: 「{phrase}」写 {claimed}，清单实际 {allow}")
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
    allow, rows = 16, 5
    base = {"docs/MESSAGE_RULES_DEBT.md": "# 允许清单里的 16 条英文债务\n\n这 16 条各自是谁"}
    assert not problems(base, allow, rows)
    bad = {"docs/MESSAGE_RULES_DEBT.md": "# 允许清单里的 17 条英文债务\n\n这 16 条各自是谁"}
    assert problems(bad, allow, rows), "a stale debt count must fail"
    rules_bad = {"docs/BUG_CLASSES.md": "## 附：失败消息的写法（我们已经这样做的六条）"}
    assert problems(rules_bad, allow, rows), "a stale rule count must fail"
    targets_bad = {"docs/WRITE_TARGETS.md": "> 一句话：已没有已知的开口\n| `split` | x | 未接 |"}
    assert problems(targets_bad, allow, rows), "an open row under 'none open' must fail"
    print("doc_counts_self_test=ok")
    return 0


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        return self_test()
    allow = len(json.loads(ALLOWLIST.read_text(encoding="utf-8"))["english"])
    bug = BUG_CLASSES.read_text(encoding="utf-8")
    rows = rule_rows(bug)
    files = {
        str(p.relative_to(ROOT)): p.read_text(encoding="utf-8")
        for p in (DEBT, BUG_CLASSES, RULES, WRITE_TARGETS)
        if p.exists()
    }
    broken = problems(files, allow, rows)
    if broken:
        print("doc_counts=broken")
        for line in broken:
            print("  -", line)
        print("  修法：改那份抄来的文档，或先改来源（清单 JSON / 规矩表格行数 / 状态列）")
        return 1
    print(f"doc_counts=ok debt={allow} rules={rows}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
