// Spreadsheet-style addresses. Data row 0 is file line 2 (line 1 is the header),
// so the first cell of column A is A2 — the same label Excel would show.

/** 0-based column index -> "A", "AA", … */
export function columnLetter(index: number): string {
  let value = Math.max(0, Math.floor(index)) + 1;
  let label = "";
  while (value > 0) {
    const rest = (value - 1) % 26;
    label = String.fromCharCode(65 + rest) + label;
    value = Math.floor((value - 1) / 26);
  }
  return label;
}

/** "AA" -> 0-based index; null for anything that is not letters only. */
export function columnIndex(label: string): number | null {
  const text = label.trim().toUpperCase();
  if (!/^[A-Z]+$/.test(text)) return null;
  let index = 0;
  for (const char of text) index = index * 26 + (char.charCodeAt(0) - 64);
  return index - 1;
}

/** (0-based data row, 0-based column) -> "B2". */
export function cellAddress(row: number, col: number): string {
  return `${columnLetter(col)}${Math.max(0, row) + 2}`;
}

export interface GridAddress {
  row: number;
  col: number;
}

/** "b12" -> { row: 10, col: 1 }; null when the text is not an address. */
export function parseAddress(text: string): GridAddress | null {
  const match = /^([A-Za-z]+)(\d+)$/.exec(text.trim());
  if (!match) return null;
  const col = columnIndex(match[1]);
  const line = Number(match[2]);
  if (col === null || !Number.isInteger(line) || line < 2) return null;
  return { row: line - 2, col };
}
