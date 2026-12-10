#!/usr/bin/env python3
"""Every asset the frontend's index.html references must exist next to it.

The expensive version of this check starts a server and requests the page; this one reads two files and tells you whether the
tarball is internally consistent. It catches the case that matters after a packaging change: a build was copied with a stale
`index.html` (pointing at `index-OLD.js`) or with an asset missing, and nothing notices until a user opens it.

    python3 scripts/check_web_assets.py <dir containing index.html>
    python3 scripts/check_web_assets.py --self-test
"""

import pathlib
import re
import sys

ASSET = re.compile(r'(?:src|href)="(/assets/[^"]+)"')


def references(index: pathlib.Path) -> list[str]:
    return sorted(set(ASSET.findall(index.read_text(encoding="utf-8", errors="ignore"))))


def missing(web_dir: pathlib.Path) -> tuple[list[str], int]:
    index = web_dir / "index.html"
    if not index.is_file():
        return (["index.html"], 0)
    found = references(index)
    if not found:
        return (["<no /assets/ references>"], 0)
    absent = [asset for asset in found if not (web_dir / asset.lstrip("/")).is_file()]
    return (absent, len(found))


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        import tempfile

        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            (root / "assets").mkdir()
            (root / "assets" / "index-abc.js").write_text("x", encoding="utf-8")
            (root / "index.html").write_text(
                '<script src="/assets/index-abc.js"></script><link href="/assets/index-abc.css">',
                encoding="utf-8",
            )
            absent, total = missing(root)
            assert total == 2, total
            assert absent == ["/assets/index-abc.css"], absent
            (root / "assets" / "index-abc.css").write_text("x", encoding="utf-8")
            assert missing(root) == ([], 2)
            (root / "index.html").write_text("<title>no assets</title>", encoding="utf-8")
            assert missing(root)[0] == ["<no /assets/ references>"]
        print("web_assets_self_test=ok")
        return 0
    if len(argv) != 1:
        print("usage: check_web_assets.py <dir>", file=sys.stderr)
        return 2
    absent, total = missing(pathlib.Path(argv[0]))
    if absent:
        print("这些引用在包里找不到：")
        for asset in absent[:10]:
            print(f"  - {asset}")
        print("web_assets=dirty")
        return 1
    print(f"web_assets=ok referenced={total}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
