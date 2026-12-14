#!/usr/bin/env python3
"""操作类文档里，照着做的人不该被坑。

两条规则，都来自一次真实的「陌生人照文档走查」（`docs/DAY_WORKFLOW_AUDIT.md`）：

1. **纯字形符号必须带可访问名。** `⚙` 只是字形，控件的无障碍名是「设置」；写 `⚙` 的人找得到，用读屏或键盘的人找不到。
2. **括号里不要放依赖数据的字面量。** `导出 xlsx（30 行）` 里的 30 是当前表的行数，换一张表就变 20，照做的人会以为点错了按钮。
   写成 `（N 行）`，或在同一处注明「随当前表而定」。

只检查带步骤表的文档（`| 步骤 |`），避免对散文类文档说教。

    python3 scripts/check_doc_steps.py
    python3 scripts/check_doc_steps.py --self-test
"""

import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
DOCS = ROOT / "docs"

# 只是看起来像按钮、实际没有名字的符号 → 它在无障碍树里的名字。
# 必须写成映射：不写成映射就只能判断「这行有没有提到按钮」，而一行里往往提到的是**别的**按钮
# ——我第一版就是这样，反例（`⚙` 后面跟着「打开表格」下拉）照样通过了。
GLYPH_NAMES = {
    "⚙": ("设置", "齿轮"),
    "⋯": ("更多",),
    "☰": ("菜单",),
    "▾": ("下拉", "展开", "按钮"),
    "▲": ("排序", "展开"),
    "▼": ("排序", "展开"),
    "✕": ("关闭",),
    "★": ("收藏",),
    "🔍": ("搜索",),
    "📌": ("固定", "钉住"),
}
# 「（30 行）」「（12 条）」这类依赖数据的字面量。
LITERAL_COUNT = re.compile(r"（\s*\d+\s*(行|条|个|列)\s*）")


def step_lines(text: str) -> list[tuple[int, str]]:
    """Only lines inside a step table (`| 步骤 |` header present)."""
    out, in_table = [], False
    for number, line in enumerate(text.splitlines(), start=1):
        if line.strip().startswith("| 步骤") or line.strip().startswith("| 动作"):
            in_table = True
            continue
        if in_table and not line.strip().startswith("|"):
            in_table = False
        if in_table:
            out.append((number, line))
    return out


def problems(path: pathlib.Path) -> list[str]:
    text = path.read_text(encoding="utf-8")
    if "| 步骤" not in text and "| 动作" not in text:
        return []
    found = []
    for number, line in step_lines(text):
        for glyph, names in GLYPH_NAMES.items():
            if glyph in line and not any(name in line for name in names):
                found.append(
                    f"{path.name}:{number} 用了字形「{glyph}」却没写它的可访问名（{'/'.join(names)}）"
                )
        for match in LITERAL_COUNT.finditer(line):
            if "随当前表" not in line and "随" not in line:
                found.append(f"{path.name}:{number} 括号里写死了「{match.group(0)}」；应写（N 行）或注明随当前表而定")
    return found


def self_test() -> int:
    assert problems_from("| 步骤 | 耗时 |\n|---|---|\n| ① | 点 `⚙` |\n") , "字形没有名字要报"
    assert problems_from("| 步骤 | 耗时 |\n|---|---|\n| ① | 点右上角齿轮（「设置」） |\n") == []
    assert problems_from("| 步骤 |\n|---|\n| ⑧ | 导出 xlsx（30 行） |\n") , "写死行数要报"
    assert problems_from("| 步骤 |\n|---|\n| ⑧ | 导出 xlsx（N 行，随当前表而定） |\n") == []
    print("doc_steps_self_test=ok")
    return 0


def problems_from(text: str) -> list[str]:
    import tempfile

    with tempfile.TemporaryDirectory() as tmp:
        target = pathlib.Path(tmp) / "sample.md"
        target.write_text(text, encoding="utf-8")
        return problems(target)


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        return self_test()
    found = []
    for path in sorted(DOCS.glob("*.md")):
        found.extend(problems(path))
    if found:
        print("\n".join(found))
        print("doc_steps=dirty")
        return 1
    print("doc_steps=ok")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
