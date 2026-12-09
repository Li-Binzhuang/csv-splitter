#!/usr/bin/env python3
"""The refusal inventory must match the source it describes.

`docs/BACKEND_REFUSALS.json` is generated from `serve.rs` and `commands/*.rs` and classified by hand. Two ways it
rots: a new English refusal appears that nobody classified, or a sentence is deleted from the code while the
inventory still claims it. Both are quiet — until a reader meets the English.

    python3 scripts/check_refusals_sync.py            # exit 1 when out of sync
    python3 scripts/check_refusals_sync.py --self-test
"""

import json
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))

from list_backend_refusals import TARGET, extract  # noqa: E402


def problems(source: list[str], inventory: dict) -> list[str]:
    # Entries are {text, rule} now, so the text is what identifies a sentence.
    mapped = {
        entry["text"] if isinstance(entry, dict) else entry for entry in inventory.get("mapped", [])
    }
    raw = {entry.get("text") for entry in inventory.get("raw", [])}
    known = mapped | raw
    found = set(source)
    out = []
    missing = sorted(found - known)
    if missing:
        out.append("源码里有清单未登记的拒绝句：")
        out += [f"  - {text}" for text in missing[:12]]
        if len(missing) > 12:
            out.append(f"  … 还有 {len(missing) - 12} 条")
        out.append("  修法：python3 scripts/list_backend_refusals.py --update 后逐条分类")
    stale = sorted(known - found)
    if stale:
        out.append("清单里有源码已不存在的句子：")
        out += [f"  - {text}" for text in stale[:12]]
    return out


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        base = {"mapped": ["a"], "raw": [{"text": "b", "why": "reason"}]}
        assert problems(["a", "b"], base) == []
        assert problems(["a", "b", "c"], base), "a new refusal must be reported"
        assert problems(["a"], base), "a vanished refusal must be reported"
        print("refusals_sync_self_test=ok")
        return 0
    try:
        inventory = json.loads(TARGET.read_text(encoding="utf-8"))
    except (OSError, ValueError) as error:
        print(f"refusals_sync=failed 读不到 {TARGET}: {error}")
        return 1
    found = problems(extract(), inventory)
    if found:
        print("\n".join(found))
        print("refusals_sync=dirty")
        return 1
    total = len(inventory.get("mapped", [])) + len(inventory.get("raw", []))
    print(f"refusals_sync=ok total={total}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
