#!/usr/bin/env python3
"""Does this browser match the renderer that owns the visual baseline?

Pixels are only comparable inside one renderer. The baseline records the Chrome version, platform and flags it was measured with; a
runner whose Chrome is a different build produces different pixels for identical CSS, and the gate then reports a red stage that says
nothing about the code.

The E2E already answers "does the stamp match" once it is running, with exit code 3. This answers it *before* a browser is started, so
a mismatched machine records a skip instead of spending ninety seconds measuring pixels nobody can compare.

    python3 scripts/lib/visual_stamp.py --baseline frontend/scripts/visual-baselines.json --browser "Chrome/158.0.8127.108"
    python3 scripts/lib/visual_stamp.py --self-test
"""

import json
import pathlib
import sys
import tempfile


def baseline_chrome(path: pathlib.Path) -> str:
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return ""
    stamp = data.get("stamp") or {}
    return str(stamp.get("chrome") or "")


def verdict(recorded: str, current: str) -> str:
    """`ok`, `unknown` or the reason they differ."""
    if not recorded or not current:
        return "unknown"  # nothing to compare: not a mismatch, the old behaviour
    if recorded == current:
        return "ok"
    return f"baseline was measured on {recorded}, this machine runs {current}"


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        with tempfile.TemporaryDirectory() as tmp:
            target = pathlib.Path(tmp) / "b.json"
            target.write_text(json.dumps({"stamp": {"chrome": "Chrome/158.0.8127.108"}}), encoding="utf-8")
            assert baseline_chrome(target) == "Chrome/158.0.8127.108"
            assert baseline_chrome(pathlib.Path(tmp) / "missing.json") == ""
        assert verdict("Chrome/1", "Chrome/1") == "ok"
        assert verdict("", "Chrome/1") == "unknown"
        assert verdict("Chrome/1", "") == "unknown"
        assert verdict("Chrome/1", "Chrome/2").startswith("baseline was measured on Chrome/1")
        print("visual_stamp_self_test=ok")
        return 0
    baseline = pathlib.Path("frontend/scripts/visual-baselines.json")
    browser = ""
    for index, arg in enumerate(argv):
        if arg == "--baseline" and index + 1 < len(argv):
            baseline = pathlib.Path(argv[index + 1])
        if arg == "--browser" and index + 1 < len(argv):
            browser = argv[index + 1]
    answer = verdict(baseline_chrome(baseline), browser)
    print(answer)
    return 0 if answer in ("ok", "unknown") else 3


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
