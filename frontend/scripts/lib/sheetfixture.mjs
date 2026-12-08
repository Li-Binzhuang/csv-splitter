// The big fixture, generated instead of remembered.
//
// Area NA failed once for a reason that had nothing to do with the code under test: the
// export-cap E2E asks for big200k.csv, /tmp/csvx-fl held only the four-row t.csv, and
// seven assertions quietly ran against the wrong sheet before the run died at a dialog
// that never appears for 4 rows. A fixture nobody remembers to copy is not a fixture.
//
// Amounts are derived from the row index rather than Math.random, so the same index is
// the same number on every machine: a diff in a later run means a real change.

export const BIG_SHEET = "big200k.csv";
export const BIG_ROWS = 200000;
export const CITIES = ["paris", "lyon", "nice", "lille", "nantes", "bordeaux", "toulouse", "marseille"];
export const HEADER = "city,amount";

/** Amount for row `index`: 1..1000, from a fixed multiplier, so it is reproducible. */
export function amountAt(index) {
  return ((Math.imul(index, 2654435761) >>> 0) % 1000) + 1;
}

/** The whole sheet as text, header included, ending in a newline. */
export function csvForRows(rowCount, cities = CITIES) {
  if (!Number.isInteger(rowCount) || rowCount < 1) {
    throw new Error(`row count must be a positive integer, got ${rowCount}`);
  }
  if (!cities.length) throw new Error("row count needs at least one city to name rows after");
  const lines = [HEADER];
  for (let index = 0; index < rowCount; index += 1) {
    lines.push(`${cities[index % cities.length]},${amountAt(index)}`);
  }
  return `${lines.join("\n")}\n`;
}

/**
 * `--rows N` as typed on the command line: 0 when absent, an error when it is not a
 * positive integer. Silence would be the worst answer — the E2E would then run against
 * whatever old sheet happened to be on disk.
 */
export function rowsFromArgs(argv) {
  const at = argv.indexOf("--rows");
  if (at < 0) return 0;
  const raw = argv[at + 1];
  if (raw === undefined) throw new Error("--rows needs a number, as in: up --rows 200000");
  const count = Number(raw);
  if (!Number.isInteger(count) || count < 1) throw new Error(`--rows must be a positive integer, got ${raw}`);
  return count;
}
