// Clipboard payload for a rectangular selection: header + one line per row,
// tab separated. Tabs and newlines inside a value would break the column
// alignment, so they become spaces; nothing else is rewritten.

export function cellText(value: string | undefined): string {
  return (value ?? "").replace(/[\t\r\n]+/g, " ");
}

export function selectionTsv(columns: string[], rows: (string | undefined)[][]): string {
  const header = columns.map(cellText).join("\t");
  const body = rows.map((row) => row.map(cellText).join("\t"));
  return [header, ...body].join("\n");
}
