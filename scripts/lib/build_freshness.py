"""Is this binary older than the sources it claims to be built from?

A stale `target/release/csvx` cost a whole night: the stress harness preferred it, reported
a bug that had already been fixed, and every conclusion drawn from it was wrong. Nothing in
the workflow noticed, because a binary is just a file with a timestamp.

    from lib.build_freshness import staleness
    state, detail = staleness("target/debug/csvx")
    if state == "stale":
        print(f"warning: {detail}")
"""

import os

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

# Everything that can change what the binary does. Missing entries are skipped.
SOURCES = ("crates", "Cargo.toml", "Cargo.lock")


def newest_source() -> tuple[float, str]:
    """(mtime, path) of the most recently touched source file."""
    newest, newest_path = 0.0, ""
    for entry in SOURCES:
        path = os.path.join(ROOT, entry)
        if os.path.isfile(path):
            modified = os.path.getmtime(path)
            if modified > newest:
                newest, newest_path = modified, entry
            continue
        for directory, _, files in os.walk(path):
            for name in files:
                if not name.endswith(".rs"):
                    continue
                candidate = os.path.join(directory, name)
                try:
                    modified = os.path.getmtime(candidate)
                except OSError:
                    continue
                if modified > newest:
                    newest, newest_path = modified, os.path.relpath(candidate, ROOT)
    return newest, newest_path


def staleness(binary: str) -> tuple[str, str]:
    """`fresh`, `stale` or `missing`, with a sentence explaining it."""
    path = binary if os.path.isabs(binary) else os.path.join(ROOT, binary)
    if not os.path.exists(path):
        return "missing", f"{binary} does not exist"
    built = os.path.getmtime(path)
    source_at, source_path = newest_source()
    if source_at > built:
        import time

        return (
            "stale",
            f"{binary} was built {time.strftime('%H:%M', time.localtime(built))} but "
            f"{source_path} changed {time.strftime('%H:%M', time.localtime(source_at))} — rebuild before trusting the result",
        )
    return "fresh", f"{binary} is newer than every source file"
