// Paste TSV into the grid: rows become `set:` operations anchored at the selection.
// The backend validates and writes one transaction, so an undo restores everything.

export interface PastePlan {
  ops: string;
  rows: number;
  cols: number;
  cells: number;
  error: string | null;
}

/** Split text into tab-separated rows; a trailing newline does not add a row. */
export function parseTsv(text: string): string[][] {
  const lines = text.replace(/\r\n/g, "\n").split("\n");
  if (lines.length > 0 && lines[lines.length - 1] === "") lines.pop();
  return lines.map((line) => line.split("\t"));
}

export function pasteShape(text: string): { rows: number; cols: number; cells: number } {
  const rows = parseTsv(text);
  const cols = rows.reduce((widest, row) => Math.max(widest, row.length), 0);
  return { rows: rows.length, cols, cells: rows.length * cols };
}

/**
 * Cells anchored at (row, col), 0-based; operations use the wire grammar
 * (`set:1-based-row:column:value`). A value containing `;` cannot survive the
 * transaction text format, so the plan refuses it instead of writing half a paste.
 */
export function buildPastePlan(
  text: string,
  row: number,
  col: number,
  columns: string[],
  totalRows: number,
): PastePlan {
  const rows = parseTsv(text);
  const cols = rows.reduce((widest, entry) => Math.max(widest, entry.length), 0);
  const empty: PastePlan = { ops: "", rows: rows.length, cols, cells: 0, error: null };
  if (text.trim() === "") return { ...empty, error: "nothing to paste" };
  if (cols === 0) return { ...empty, error: "nothing to paste" };
  if (col + cols > columns.length) {
    return { ...empty, error: `selection is too close to the last column (${cols} column(s) do not fit)` };
  }
  if (row + rows.length > totalRows) {
    return { ...empty, error: "paste would run past the last row" };
  }
  const ops: string[] = [];
  for (let offset = 0; offset < rows.length; offset += 1) {
    for (let width = 0; width < rows[offset].length; width += 1) {
      const value = rows[offset][width];
      if (value.includes(";")) {
        return { ...empty, error: `row ${offset + 1}, column ${width + 1} contains ';'` };
      }
      const column = columns[col + width];
      if (!column) continue;
      ops.push(`set:${row + offset + 1}:${column}:${value}`);
    }
  }
  return { ops: ops.join(";"), rows: rows.length, cols, cells: ops.length, error: null };
}
