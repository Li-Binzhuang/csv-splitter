#!/usr/bin/env python3
"""The five failure-message rules, as far as a machine can check them.

`docs/BUG_CLASSES.md` records the rules and `docs/MESSAGE_LANGUAGE_AUDIT.md` the before/after.
Prose is easy to forget; this scans the source for the three mechanically detectable ones:

  1. no bare OS code (`os error 13`) in user-facing text — the Chinese sentence says 错误码, so
     an English errno means the mapping was bypassed;
  2. no pure-English failure sentence unless it is on the reviewed allowlist, so new English
     debt cannot be added silently (the allowlist is the acknowledged remainder, not a target);
  3. translating must not delete the diagnosis — a generic Chinese sentence followed by a
     Rust enum in brackets (`读写失败（InvalidInput）`) is exactly what the first attempt did.

**What this guard misses**（必须和实现一起读）：
  - 语境识别靠 `error`/`hint`/`eprintln!`/`bad_request` 这些关键词；**没有这些词的 match 分支要显式点名**
    （12-17 实测：`PathError::NotFound` 那一支漏掉了，注入 `no such file inside the served directory` 时守卫没红；
    现在 `Self::NotFound` 等写进 `FAILURE_CONTEXT`）。**新增错误类型时必须同步加进这个正则，否则它就是盲区。**
  - 只扫 `serve.rs` 与 `commands/*.rs` 的源码字面量；**前端把 API 文案再加工后的问题**（拼接、错误 hint）不在这里查，
    只能靠浏览器实测或前端单测。
  - 不判断「句子是否说清了下一步」——那需要人读；守卫只拦能被机械判的三类。

    python3 scripts/check_message_rules.py            # exit 1 when a rule breaks
    python3 scripts/check_message_rules.py --self-test
    python3 scripts/check_message_rules.py --update-allowlist   # after a reviewed rename
"""

import json
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
TARGETS = [ROOT / "crates/cli/src/serve.rs"] + sorted((ROOT / "crates/cli/src/commands").glob("*.rs"))
ALLOWLIST = ROOT / "docs/MESSAGE_RULES_ALLOWLIST.json"
CJK = re.compile(r"[\u4e00-\u9fff]")
STRING = re.compile(r'"((?:[^"\\]|\\.)*)"')
OS_ERROR = re.compile(r"os error \d+")
GENERIC_ENUM = re.compile(r"读写失败（[A-Za-z][A-Za-z0-9_:]*）")
# A literal is "failure-facing" when it sits on a line that emits or labels a failure.
FAILURE_CONTEXT = re.compile(
    r"error|hint|eprintln!|bad_request|println!\(\"✗|Self::(?:Missing|NotFound|OutsideRoot|NotAFile)"
)
# Structural fragments (JSON punctuation, format placeholders, paths) are machine identifiers,
# not sentences for people: keep them out so the allowlist stays readable.
STRUCTURAL = re.compile(r"[{}:,%\\=]|[\"\']|^\W")
MACHINE = re.compile(r"^(?:$|--|\{\}|%|\d|path$|path=|exit |\d+$|[a-z_]+$)")


def literals(path: pathlib.Path) -> list[tuple[int, str]]:
    out = []
    for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        if line.lstrip().startswith("//") or not FAILURE_CONTEXT.search(line):
            continue
        for match in STRING.finditer(line):
            text = match.group(1).replace("\\n", " ").replace('\\"', '"')
            if text and " " in text and not STRUCTURAL.search(text) and len(text) >= 8:
                out.append((number, text))
    return out


def problems(found: dict[str, list[tuple[int, str]]], allowlist: set[str]) -> list[str]:
    out = []
    for path, items in found.items():
        for line, text in items:
            if OS_ERROR.search(text):
                out.append(f"{path}:{line} 裸 OS 码：{text!r}")
            if GENERIC_ENUM.search(text):
                out.append(f"{path}:{line} 泛化句吞了枚举值：{text!r}")
            if not CJK.search(text) and not MACHINE.match(text) and text not in allowlist:
                out.append(f"{path}:{line} 纯英文失败句（未在清单里）：{text!r}")
    return out


def self_test() -> int:
    allowed = {"the value changed; nothing was written"}
    cases = {
        "ok_chinese": [(1, "找不到这个文件")],
        "ok_allowlisted": [(1, "the value changed; nothing was written")],
        "bare_os": [(1, "Permission denied (os error 13)")],
        "english": [(1, "cannot open the sheet")],
        "swallowed": [(1, "读写失败（InvalidInput）")],
    }
    assert not problems({"f": cases["ok_chinese"]}, allowed)
    # 旧债必须继续绿：清单的意义是「已承认」，不是「永久红」，否则门禁会被学会忽略。
    assert not problems({"f": cases["ok_allowlisted"]}, allowed)
    bare = problems({"f": cases["bare_os"]}, allowed)
    assert bare and "裸 OS 码" in bare[0], "bare os code must fail and say why"
    english = problems({"f": cases["english"]}, allowed)
    assert english and "纯英文失败句（未在清单里）" in english[0], "unlisted English must fail and say why"
    swallowed = problems({"f": cases["swallowed"]}, allowed)
    assert swallowed and "泛化句吞了枚举值" in swallowed[0], "generic + enum must fail and say why"
    print("message_rules_self_test=ok")
    return 0


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        return self_test()
    found = {str(path.relative_to(ROOT)): literals(path) for path in TARGETS}
    if "--update-allowlist" in argv:
        english = sorted(
            {text for items in found.values() for _, text in items if not CJK.search(text) and not MACHINE.match(text)}
        )
        ALLOWLIST.write_text(
            json.dumps({"why": "已复核、暂时保留的英文失败句；新增一条必须有人在这里签字", "english": english}, ensure_ascii=False, indent=1)
            + "\n",
            encoding="utf-8",
        )
        print(f"message_rules_allowlist=updated entries={len(english)}")
        return 0
    allowed = set(json.loads(ALLOWLIST.read_text(encoding="utf-8"))["english"]) if ALLOWLIST.exists() else set()
    broken = problems(found, allowed)
    if broken:
        print("message_rules=broken")
        for line in broken[:20]:
            print("  -", line)
        if len(broken) > 20:
            print(f"  … 还有 {len(broken) - 20} 条")
        print("  修法：把句子写成中文，或（确实要暂时保留）在 docs/MESSAGE_RULES_ALLOWLIST.json 签字")
        return 1
    total = sum(len(items) for items in found.values())
    print(f"message_rules=ok checked={total} allowlisted={len(allowed)}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
