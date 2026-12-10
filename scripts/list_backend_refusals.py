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
    # The core crate's errors travel out through /export, /gate and /filter, so they reach the same reader. The
    # inventory was CLI-only for a round, which meant half of what a person can actually see was unlisted.
    *sorted((ROOT / "crates/core/src").rglob("*.rs")),
]

# Sentences a reader can meet: they explain a refusal, not a developer precondition. Developer-shaped ones
# ("chunks must be positive") stay out of the drawer because the interface never sends them.
REFUSAL = re.compile(
    r"^(no such|not found|cannot|could not|unknown|unsupported|is not|are not|needs|must|only|this |the value |"
    r"a new |too many|nothing to|already|duplicate|missing|invalid)",
    re.IGNORECASE,
)
LITERAL = re.compile(r'"((?:[^"\\]|\\.){12,120})"')


# Strings that match the shape of a refusal but never reach a reader: XLSX attribute values, errno names, enum
# members. Listing them beats tuning a regex until it happens to exclude them.
NOT_SENTENCES = {
    "duplicateValues",
    'duplicateValues\\"',
    "invalid_request",
    "no such process",
    "duplicate.tmp",
}


def extract() -> list[str]:
    found: set[str] = set()
    for path in SOURCES:
        for text in LITERAL.findall(path.read_text(encoding="utf-8", errors="ignore")):
            if not REFUSAL.match(text):
                continue
            # Not sentences: a literal that spans lines (a format! template or a comment caught mid-string), a bare
            # identifier (duplicateValues, invalid_request), or a filename fragment. They are not shown to anybody.
            if "\n" in text or "///" in text:
                continue
            # A single token — an enum value, a filename, an XLSX attribute — is never a sentence.
            if re.fullmatch(r"[A-Za-z0-9_.\\\"-]+", text):
                continue
            if text.strip('"') in NOT_SENTENCES:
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
        mapped = [
            entry for entry in previous.get("mapped", [])
            if (entry["text"] if isinstance(entry, dict) else entry) in refusals
        ]
        raw = [entry for entry in previous.get("raw", []) if entry.get("text") in refusals]
        known = {entry["text"] if isinstance(entry, dict) else entry for entry in mapped} | {
            entry["text"] for entry in raw
        }
        for text in refusals:
            if text not in known:
                raw.append({"text": text, "why": ""})
        # `mapped` entries are {text, rule} now, so sort by text rather than comparing dicts.
        ordered = sorted(mapped, key=lambda entry: entry["text"] if isinstance(entry, dict) else entry)
        TARGET.write_text(
            json.dumps({"mapped": ordered, "raw": raw}, ensure_ascii=False, indent=2) + "\n",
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
