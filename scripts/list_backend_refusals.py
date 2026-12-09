#!/usr/bin/env python3
"""List the English refusal sentences the backend can hand to the interface.

The interface is Chinese and the backend's `error` fields are English. Rounds 1701–1755 translated them one
at a time, each time after a user hit one; that is a mechanism with a lag of "whenever somebody notices".
This script produces the inventory, and `frontend/tests/refusals.test.mjs` fails when a refusal exists that
is neither translated nor explicitly allowed to stay English.

    python3 scripts/list_backend_refusals.py            # print the inventory
    python3 scripts/list_backend_refusals.py --update   # rewrite docs/BACKEND_REFUSALS.json
"""

import json
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
TARGET = ROOT / "docs" / "BACKEND_REFUSALS.json"
SOURCES = [
    ROOT / "crates/cli/src/serve.rs",
    *sorted((ROOT / "crates/cli/src/commands").glob("*.rs")),
]

# Sentences a reader can meet: they explain a refusal, not a developer precondition. Developer-shaped ones
# ("chunks must be positive") stay out of the drawer because the interface never sends them.
REFUSAL = re.compile(
    r"^(no such|not found|cannot|could not|unknown|unsupported|is not|are not|needs|must|only|this |the value |"
    r"a new |too many|nothing to|already|duplicate|missing|invalid)",
    re.IGNORECASE,
)
LITERAL = re.compile(r'"((?:[^"\\]|\\.){12,120})"')


def extract() -> list[str]:
    found: set[str] = set()
    for path in SOURCES:
        for text in LITERAL.findall(path.read_text(encoding="utf-8", errors="ignore")):
            if not REFUSAL.match(text):
                continue
            if "{" in text and "}" in text and not re.search(r"\{[a-z_]+\}", text):
                continue  # a format template for developers, not a sentence
            found.add(text.strip())
    return sorted(found)


def main(argv: list[str]) -> int:
    refusals = extract()
    if "--update" in argv:
        try:
            previous = json.loads(TARGET.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            previous = {}
        mapped = [entry for entry in previous.get("mapped", []) if entry in refusals]
        raw = [entry for entry in previous.get("raw", []) if entry.get("text") in refusals]
        known = {entry for entry in mapped} | {entry["text"] for entry in raw}
        for text in refusals:
            if text not in known:
                raw.append({"text": text, "why": ""})
        TARGET.write_text(
            json.dumps({"mapped": sorted(mapped), "raw": raw}, ensure_ascii=False, indent=2) + "\n",
            encoding="utf-8",
        )
        print(f"backend_refusals=updated total={len(refusals)} mapped={len(mapped)} raw={len(raw)}")
        return 0
    print(f"backend_refusals={len(refusals)}")
    for text in refusals:
        print(" -", text)
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
