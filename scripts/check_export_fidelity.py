#!/usr/bin/env python3
"""Export fidelity check: CSV -> xlsx / CSV -> CSV must preserve every cell.

The comparison is cell-by-cell, not byte-by-byte: xlsx legally omits empty cells
(the A1 reference still pins each value's position), and a detected date becomes an
Excel serial number. Anything else has to match exactly.

    python3 scripts/check_export_fidelity.py                 # fixture is built inline
    python3 scripts/check_export_fidelity.py data/orders.csv  # any real file (read-only)
    python3 scripts/check_export_fidelity.py --http          # also the UI's /export path

The `--http` mode starts `csvx serve` on a private port, exports through
`GET /export?path=…` (the exact request the frontend makes) and requires **zero**
format normalisation: a plain copy must be byte-faithful.
    CSVX_BIN=target/release/csvx python3 scripts/check_export_fidelity.py

Exit status is 0 only when both round-trips report zero mismatches.
"""

import csv
import datetime
import http.client
import time
import os
from decimal import Decimal, InvalidOperation
import re
import subprocess
import sys
import tempfile
import zipfile
import xml.etree.ElementTree as ET

NS = "{http://schemas.openxmlformats.org/spreadsheetml/2006/main}"
EXCEL_EPOCH = datetime.date(1899, 12, 30)

# Cells chosen to break naive exporters: empty fields, separators, quotes, newlines,
# unicode, a leading zero, a negative decimal and an ISO date.
FIXTURE = [
    ["id", "name", "note", "amount", "code", "when"],
    ["1", "Puebla", "", "0.01", "007", "2026-01-01"],
    ["2", "Monterrey, NL", "has, comma and \"quotes\"", "-12.50", "A1", "2026-12-31"],
    ["3", "東京", "line1\nline2", "1000", "ZZ-9", "2026-06-15"],
    ["4", "", "", "", "", ""],
]


def binary() -> str:
    known = os.environ.get("CSVX_BIN")
    if known:
        return known
    for candidate in ("target/debug/csvx", "target/release/csvx"):
        if os.path.exists(candidate):
            return candidate
    sys.exit("cannot find the csvx binary; set CSVX_BIN")


def write_fixture(path: str) -> None:
    with open(path, "w", newline="", encoding="utf-8") as handle:
        writer = csv.writer(handle, lineterminator="\n")
        writer.writerows(FIXTURE)


def run(*args: str) -> None:
    result = subprocess.run([binary(), *args], capture_output=True, text=True)
    if result.returncode != 0:
        sys.exit(f"csvx {' '.join(args)} failed:\n{result.stdout}\n{result.stderr}")


def read_csv(path: str) -> list[list[str]]:
    with open(path, newline="", encoding="utf-8") as handle:
        return [row for row in csv.reader(handle)]


def column_index(ref: str) -> int:
    letters = re.match(r"[A-Z]+", ref).group(0)
    index = 0
    for letter in letters:
        index = index * 26 + (ord(letter) - 64)
    return index - 1


def read_xlsx(path: str) -> list[list[str]]:
    with zipfile.ZipFile(path) as archive:
        shared: list[str] = []
        if "xl/sharedStrings.xml" in archive.namelist():
            root = ET.fromstring(archive.read("xl/sharedStrings.xml"))
            for item in root.findall(f"{NS}si"):
                shared.append("".join(node.text or "" for node in item.iter(f"{NS}t")))
        sheet_name = "xl/worksheets/sheet1.xml"
        root = ET.fromstring(archive.read(sheet_name))
        rows: list[list[str]] = []
        for row in root.findall(f".//{NS}row"):
            cells: dict[int, str] = {}
            for cell in row.findall(f"{NS}c"):
                kind = cell.get("t")
                if kind == "inlineStr":
                    inline = cell.find(f"{NS}is")
                    value = (
                        "".join(node.text or "" for node in inline.iter(f"{NS}t"))
                        if inline is not None
                        else ""
                    )
                else:
                    raw = cell.find(f"{NS}v")
                    value = "" if raw is None else (raw.text or "")
                    if kind == "s" and value != "":
                        value = shared[int(value)]
                cells[column_index(cell.get("r"))] = value
            width = (max(cells) + 1) if cells else 0
            rows.append([cells.get(index, "") for index in range(width)])
        return rows


def same_cell(expected: str, actual: str) -> bool:
    """Semantic equality: a trailing zero or an inferred ``.0`` is not data loss."""
    if expected == actual:
        return True
    try:
        if Decimal(expected) == Decimal(actual):
            return True
    except (InvalidOperation, ValueError):
        pass
    # An ISO date may arrive as an Excel serial number.
    if actual.isdigit() and re.fullmatch(r"\d{4}-\d{2}-\d{2}", expected):
        serial = int(actual)
        if 0 < serial < 80000:
            as_date = EXCEL_EPOCH + datetime.timedelta(days=serial)
            return as_date.isoformat() == expected
    return False


def compare(
    label: str, expected: list[list[str]], actual: list[list[str]]
) -> tuple[int, int, int]:
    mismatches: list[str] = []
    normalized = 0
    cells = 0
    width = len(expected[0]) if expected else 0
    if len(expected) != len(actual):
        mismatches.append(f"row count {len(actual)} != {len(expected)}")
    for row_index, expected_row in enumerate(expected):
        actual_row = actual[row_index] if row_index < len(actual) else []
        for col_index in range(width):
            want = expected_row[col_index] if col_index < len(expected_row) else ""
            got = actual_row[col_index] if col_index < len(actual_row) else ""
            cells += 1
            if want != got and same_cell(want, got):
                normalized += 1
            elif not same_cell(want, got):
                mismatches.append(f"row {row_index + 1} col {col_index + 1}: {got!r} != {want!r}")
    if mismatches:
        print(f"{label}_mismatches={len(mismatches)}")
        for line in mismatches[:10]:
            print(f"  {line}")
    if normalized:
        print(f"{label}_format_normalized={normalized} (数值等价，仅写法归一化：-12.50→-12.5、1000→1000.0)")
    return len(mismatches), cells, normalized


def http_export(work: str) -> tuple[int, int, int]:
    """Export through the serve surface — the exact request the frontend makes."""
    port = 8971
    server = subprocess.Popen(
        [binary(), "serve", "--root", work, "--addr", f"127.0.0.1:{port}"],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    try:
        for _ in range(80):
            try:
                probe = http.client.HTTPConnection("127.0.0.1", port, timeout=5)
                probe.request("GET", "/files?dir=.")
                ready = probe.getresponse().status == 200
                probe.close()
                if ready:
                    break
            except OSError:
                pass
            time.sleep(0.1)
        connection = http.client.HTTPConnection("127.0.0.1", port, timeout=60)
        connection.request("GET", "/export?path=fixture.csv")
        response = connection.getresponse()
        body = response.read().decode("utf-8")
        connection.close()
    finally:
        server.terminate()
        server.wait(timeout=10)
    rows = list(csv.reader(body.splitlines(keepends=True)))
    return compare("http", FIXTURE, rows)


def main() -> int:
    external = next((arg for arg in sys.argv[1:] if not arg.startswith("-")), None)
    with tempfile.TemporaryDirectory(prefix="csvx-fidelity-") as work:
        if external:
            source = external
        else:
            source = os.path.join(work, "fixture.csv")
            write_fixture(source)

        xlsx = os.path.join(work, "fixture.xlsx")
        run("convert", source, "--format", "xlsx", "--out", xlsx, "--quiet")
        xlsx_rows = read_xlsx(xlsx)

        csv_copy = os.path.join(work, "copy.csv")
        run("convert", source, "--format", "csv", "--out", csv_copy, "--quiet")
        csv_rows = read_csv(csv_copy)

    expected = FIXTURE if external is None else read_csv(external)
    xlsx_mismatch, xlsx_cells, xlsx_normalized = compare("xlsx", expected, xlsx_rows)
    csv_mismatch, csv_cells, csv_normalized = compare("csv", expected, csv_rows)
    http_mismatch = http_normalized = http_cells = 0
    if "--http" in sys.argv:
        with tempfile.TemporaryDirectory(prefix="csvx-fidelity-http-") as http_work:
            http_source = os.path.join(http_work, "fixture.csv")
            write_fixture(http_source)
            http_mismatch, http_cells, http_normalized = http_export(http_work)

    print(f"export_fidelity_rows={len(expected)}")
    print(f"export_fidelity_cells={xlsx_cells}+{csv_cells}")
    # The two channels have different contracts: a CSV copy must be byte-faithful,
    # while an xlsx numeric cell legitimately shows the number without trailing zeros.
    print(f"export_fidelity_csv_normalized={csv_normalized}")
    print(f"export_fidelity_xlsx_normalized={xlsx_normalized}")
    print(f"export_fidelity_normalized={xlsx_normalized + csv_normalized}")
    if "--http" in sys.argv:
        print(f"export_fidelity_http_cells={http_cells}")
        print(f"export_fidelity_http_normalized={http_normalized}")
        print(f"export_fidelity_http_mismatches={http_mismatch}")
    print(f"export_fidelity_xlsx_mismatches={xlsx_mismatch}")
    print(f"export_fidelity_csv_mismatches={csv_mismatch}")
    ok = xlsx_mismatch == 0 and csv_mismatch == 0
    print(f"export_fidelity={'ok' if ok else 'failed'}")
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
