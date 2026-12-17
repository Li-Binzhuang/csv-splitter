#!/usr/bin/env python3
"""Every browser script must be run by something, or say why not.

Round 1780 found `check_pivotchart_e2e.mjs` broken since a dialog was renamed two rounds earlier: no gate ran it, so nothing
noticed. There are 26 E2E scripts and five are referenced anywhere in scripts/ or the workflows — the other twenty-one are
either run by hand or, more often, not run at all.

This compares the scripts on disk with `docs/E2E_WIRING.json`. A script that is not wired must carry a reason (what it needs
that the gate cannot give it); a script that is wired must not be listed as exempt. Adding a new E2E script therefore forces
a decision instead of quietly adding a file nobody runs.

The wired scripts are additionally handed to `node --check`. Written-but-unparseable is exactly the "the name is in the stage
but the script cannot run" case the text search cannot see; the full run still happens later in the ui-e2e stage (about 69 s),
so this is the cheap early half, not a substitute for executing them.

    python3 scripts/check_e2e_wiring.py              # exit 1 when out of sync
    python3 scripts/check_e2e_wiring.py --update     # rewrite the inventory (reasons are kept)
    python3 scripts/check_e2e_wiring.py --self-test
"""

import json
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
SCRIPTS = ROOT / "frontend" / "scripts"
TARGET = ROOT / "docs" / "E2E_WIRING.json"
# Where a script counts as "run by the gate": shell stages, CI workflows, and the frontend's npm scripts.
RUNNERS = [
    *sorted((ROOT / "scripts").glob("*.sh")),
    *sorted((ROOT / ".github" / "workflows").glob("*.yml")),
    ROOT / "frontend" / "package.json",
]


def scripts() -> list[str]:
    return sorted(path.name for path in SCRIPTS.glob("check_*e2e*.mjs"))


def wired(names: list[str]) -> set[str]:
    text = "\n".join(path.read_text(encoding="utf-8", errors="ignore") for path in RUNNERS if path.exists())
    return {name for name in names if re.search(re.escape(name), text)}


def problems(names: list[str], inventory: dict) -> list[str]:
    referenced = wired(names)
    exempt = {entry["script"]: entry for entry in inventory.get("exempt", [])}
    out = []
    unknown = sorted(set(exempt) - set(names))
    if unknown:
        out.append("清单里写了不存在的脚本：")
        out += [f"  - {name}" for name in unknown[:10]]
    silent = sorted(set(names) - referenced - set(exempt))
    if silent:
        out.append("这些 E2E 脚本没有被任何门禁调用，也没有写理由：")
        out += [f"  - {name}" for name in silent[:12]]
        if len(silent) > 12:
            out.append(f"  … 还有 {len(silent) - 12} 个")
        out.append("  修法：接进 scripts/check_ui_e2e.sh，或写进 docs/E2E_WIRING.json 的 exempt 并说明缺什么")
    stale = sorted(name for name in exempt if name in referenced)
    if stale:
        out.append("这些脚本已经接进门禁，清单里的豁免该删了：")
        out += [f"  - {name}" for name in stale]
    blank = sorted(name for name, entry in exempt.items() if len(entry.get("why", "").strip()) < 10)
    if blank:
        out.append("豁免理由太短（要写清缺什么）：")
        out += [f"  - {name}" for name in blank]
    return out


def unparseable(names: set[str]) -> list[str]:
    """`node --check` every wired script: parsed but not run, so a syntax error is caught before the browser stage."""
    broken = []
    for name in sorted(names):
        result = subprocess.run(
            ["node", "--check", str(SCRIPTS / name)],
            capture_output=True,
            text=True,
            timeout=10,
        )
        if result.returncode != 0:
            detail = [line.strip() for line in (result.stderr or result.stdout).splitlines() if line.strip()]
            useful = next((line for line in detail if "SyntaxError" in line or "ReferenceError" in line), None)
            if useful is None:
                useful = next((line for line in detail if f"/{name}:" in line or line.startswith(name)), detail[0] if detail else "node --check failed")
            broken.append(f"{name}: {useful}")
    return broken


def bare_timeouts(path: Path) -> list[int]:
    """Lines that run `timeout` directly.

    `timeout` is GNU coreutils and macOS runners do not have it: `env: timeout: No such file or directory` killed the pivotchart stage
    there while it passed on the developer machine. Scripts must go through the helper in scripts/lib/e2e_stage.sh, which prefers
    timeout/gtimeout and otherwise runs the command.
    """
    found = []
    for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), start=1):
        stripped = line.strip()
        if stripped.startswith("#") or "with_timeout" in stripped:
            continue
        if re.search(r"(^|[\s(])timeout[ \t]+\d+", line):
            found.append(number)
        # `env ... with_timeout` asks env to execute a shell function, which does not exist as a binary.
        if re.search(r"\benv\b.*\bwith_timeout\b", line):
            found.append(number)
    return found


def main(argv: list[str]) -> int:
    names = scripts()
    if "--self-test" in argv:
        # A name that no runner mentions, and one that every runner does.
        silent = "zzz_e2e.mjs"
        wired_name = "check_notice_e2e.mjs"
        exempt = {"exempt": [{"script": silent, "why": "需要真实下载目录，门禁里没有"}]}
        assert problems([wired_name], {"exempt": []}) == [], "已接进门禁的脚本不该报"
        assert problems([silent], {"exempt": []}), "未接且未豁免要报"
        assert problems([silent], exempt) == [], "写了理由的豁免不报"
        assert problems([wired_name], {"exempt": [{"script": wired_name, "why": "已经接进门禁了"}]}), "已接进门禁却还挂着豁免要报"
        assert problems([silent], {"exempt": [{"script": silent, "why": "太短"}]}), "理由太短要报"
        # A name in the inventory that is not among the scripts on disk.
        assert problems([], {"exempt": [{"script": "gone_e2e.mjs", "why": "文件早删了，清单还留着"}]}), "清单里的僵尸条目要报"
        # 裸 `timeout` 会让 macOS runner 直接失败（没有 GNU coreutils）：自测用临时文件验证能抓到。
        import tempfile

        with tempfile.TemporaryDirectory() as tmp:
            bad = pathlib.Path(tmp) / "check_bad_e2e.sh"
            bad.write_text("timeout 180 node x.mjs\n", encoding="utf-8")
            assert bare_timeouts(bad), "裸 timeout 要报"
            good = pathlib.Path(tmp) / "check_good_e2e.sh"
            good.write_text("with_timeout 180 node x.mjs\n", encoding="utf-8")
            assert not bare_timeouts(good), "走 helper 不报"
        print("e2e_wiring_self_test=ok")
        return 0
    if "--update" in argv:
        try:
            previous = json.loads(TARGET.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            previous = {"exempt": []}
        referenced = wired(names)
        keep = {entry["script"]: entry for entry in previous.get("exempt", []) if entry["script"] in names}
        for name in names:
            if name not in referenced and name not in keep:
                keep[name] = {"script": name, "why": ""}
        TARGET.write_text(
            json.dumps({"exempt": [keep[name] for name in sorted(keep)]}, ensure_ascii=False, indent=2) + "\n",
            encoding="utf-8",
        )
        print(f"e2e_wiring=updated scripts={len(names)} wired={len(referenced)} exempt={len(keep)}")
        return 0
    try:
        inventory = json.loads(TARGET.read_text(encoding="utf-8"))
    except (OSError, ValueError) as error:
        print(f"e2e_wiring=failed 读不到 {TARGET}: {error}")
        return 1
    found = problems(names, inventory)
    runner = ROOT / "scripts" / "check_ui_e2e.sh"
    if runner.exists():
        for number in bare_timeouts(runner):
            found.append(f"scripts/check_ui_e2e.sh:{number} 直接调用了 timeout（macOS runner 没有它，改用 with_timeout）")
    # 文字里出现了名字，不等于那个脚本还能跑：把已接线的脚本交给 `node --check`。
    # 完整执行仍在 ui-e2e 阶段（约 69 s），这里只做解析器层面的早失败。
    broken = unparseable(wired(names))
    if broken:
        found.append("这些已接线的脚本连解析都过不去（接线对、跑不通）：")
        found += [f"  - {line}" for line in broken[:12]]
    if found:
        print("\n".join(found))
        print("e2e_wiring=dirty")
        return 1
    print(f"e2e_wiring=ok scripts={len(names)} wired={len(wired(names))} exempt={len(inventory['exempt'])}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
