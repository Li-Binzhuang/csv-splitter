#!/usr/bin/env python3
"""「批量转换绝不动原文件」的可复现证据。

界面上的批量转换走的是后端 `/convert`（每张一次，写到新目录）。这个脚本不启服务器，直接用 CLI 做同样的事：
把一份混合编码的目录逐张转成 UTF-8 写进新目录，然后**对原目录每个文件做 sha256 比对**——
原文件一个字节都没变，才算这条红线成立。

    python3 scripts/check_batch_convert_originals.py
    python3 scripts/check_batch_convert_originals.py --keep   # 留下临时目录方便手工核对
"""

import hashlib
import pathlib
import shutil
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
BINARY = ROOT / "target" / "debug" / "csvx"


def digest(path: pathlib.Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def write_fixture(directory: pathlib.Path) -> None:
    """10 张 UTF-8 / 6 张 GBK / 2 张 UTF-16LE / 2 张列数不齐——与走查时用的是同一副夹具。"""
    rows = ["id,city,amount"] + [f"{i},城市{i % 5},{i * 9}" for i in range(20)]
    for index in range(10):
        (directory / f"u8-{index:02d}.csv").write_text("\n".join(rows) + "\n", encoding="utf-8")
    for index in range(6):
        (directory / f"gbk-{index:02d}.csv").write_text("\n".join(rows) + "\n", encoding="gbk")
    for index in range(2):
        (directory / f"u16-{index:02d}.csv").write_text("\n".join(rows) + "\n", encoding="utf-16-le")
    ragged = ["id,city,amount"] + [f"{i},c{i},{i * 6}" + (",X" if i in (3, 7) else "") for i in range(20)]
    for index in range(2):
        (directory / f"ragged-{index:02d}.csv").write_text("\n".join(ragged) + "\n", encoding="utf-8")


def main(argv: list[str]) -> int:
    if not BINARY.exists():
        print(f"missing binary: {BINARY}（先 cargo build -p csvx-cli）")
        return 1
    work = pathlib.Path(tempfile.mkdtemp(prefix="csvx-batch-"))
    source = work / "source"
    target = work / "utf8-20260101-000000"
    source.mkdir()
    write_fixture(source)
    before = {path.name: digest(path) for path in sorted(source.glob("*.csv"))}
    print(f"原目录 {len(before)} 张表")

    failures = []
    for path in sorted(source.glob("*.csv")):
        out = target / path.name
        result = subprocess.run(
            [str(BINARY), "convert", str(path), "--from", "auto", "--to", "utf-8", "--out", str(out)],
            capture_output=True,
            text=True,
        )
        if result.returncode != 0:
            failures.append(f"{path.name}: {result.stderr.strip()[:120]}")

    # 1) 原文件必须一字节未变
    after = {path.name: digest(path) for path in sorted(source.glob("*.csv"))}
    changed = [name for name in before if before[name] != after.get(name)]
    # 2) 不能有文件被写回原目录（新目录之外不该出现新文件）
    stray = sorted(path.name for path in source.iterdir() if path.name not in before)

    converted = sorted(target.glob("*.csv")) if target.exists() else []
    utf8_ok = []
    for path in converted:
        try:
            path.read_bytes().decode("utf-8")
            utf8_ok.append(path.name)
        except UnicodeDecodeError:
            pass

    print(f"转换结果 {len(converted)} 张，可按 UTF-8 解码 {len(utf8_ok)} 张")
    print(f"原文件变动 {len(changed)} 个，原目录多出文件 {len(stray)} 个，失败 {len(failures)} 张")
    for line in failures + changed + stray:
        print("  ✗", line)

    ok = not failures and not changed and not stray and len(converted) == len(before) and len(utf8_ok) == len(converted)
    print(f"batch_convert_originals={'ok' if ok else 'dirty'}")
    if "--keep" in argv:
        print(f"临时目录保留: {work}")
    else:
        shutil.rmtree(work, ignore_errors=True)
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
