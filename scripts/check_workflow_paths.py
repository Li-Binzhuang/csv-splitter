#!/usr/bin/env python3
"""A CI job must run when the files it executes change.

The macOS gate runs `scripts/gate.sh`, which runs the e2e stage, which runs `scripts/check_ui_e2e.sh` and the `frontend/scripts/*.mjs`
probes. Its push filter listed only crates/Cargo/gate.sh, so two commits that changed nothing but those e2e scripts never triggered it —
including the fix for the missing `timeout` on that runner, which therefore went unverified on the platform it was written for.

This checks the two workflows that filter on paths (macos.yml, windows.yml) against the files the gate actually executes.

    python3 scripts/check_workflow_paths.py
    python3 scripts/check_workflow_paths.py --self-test
"""

import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
# What each workflow actually executes. macos.yml runs the gate, which runs the e2e scripts; windows.yml only builds the binary and
# runs it from an inline PowerShell step, so scripts/ is not its business and demanding a filter for them would be noise.
EXECUTED = {
    "macos.yml": (
        "scripts/gate.sh",
        "scripts/dev.sh",
        "scripts/check_ui_e2e.sh",
        "scripts/lib/e2e_stage.sh",
        "scripts/check_e2e_wiring.py",
        "frontend/scripts/check_firstrun_e2e.mjs",
        "frontend/scripts/lib/fixture.mjs",
    ),
    "windows.yml": (),
}


def push_paths(text: str) -> list[str]:
    """The push filter's paths, in order. Empty means the workflow runs on every push."""
    block = text.split("push:", 1)[1] if "push:" in text else ""
    block = block.split("\n  pull_request", 1)[0]
    return re.findall(r'-\s+"([^"]+)"', block)


def covers(pattern: str, path: str) -> bool:
    if pattern.endswith("/**"):
        return path.startswith(pattern[: -len("/**")] + "/") or path == pattern[: -len("/**")]
    return pattern == path


def uncovered(text: str, executed: tuple[str, ...]) -> list[str]:
    allowed = push_paths(text)
    if not allowed:
        return []
    return [path for path in executed if not any(covers(pattern, path) for pattern in allowed)]


def self_test() -> int:
    narrow = 'on:\n  push:\n    paths:\n      - "crates/**"\n  pull_request:\n    paths:\n      - "crates/**"\n'
    assert uncovered(narrow, ("scripts/gate.sh",)) == ["scripts/gate.sh"]
    wide = 'on:\n  push:\n    paths:\n      - "scripts/**"\n      - "frontend/scripts/**"\n  pull_request:\n'
    assert uncovered(wide, ("scripts/gate.sh", "frontend/scripts/x.mjs")) == []
    assert uncovered("on:\n  push:\n", ("scripts/gate.sh",)) == [], "没有过滤就是每次都跑"
    print("workflow_paths_self_test=ok")
    return 0


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        return self_test()
    found = []
    for name, executed in EXECUTED.items():
        path = ROOT / ".github" / "workflows" / name
        if not path.is_file():
            continue
        for missing in uncovered(path.read_text(encoding="utf-8"), executed):
            found.append(f"{name}: 路径过滤没覆盖 {missing}（改了它不会触发这个 job）")
    if found:
        print("\n".join(found))
        print("workflow_paths=dirty")
        return 1
    print("workflow_paths=ok")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
