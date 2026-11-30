// CSV for the selected rows. Data comes from /rows; this only formats and
// escapes one line per selected row.

function escape(value: string): string {
  if (/[",\n\r]/.test(value)) return `"${value.replace(/"/g, '""')}"`;
  return value;
}

export function buildSelectionCsv(
  columns: readonly string[],
  rows: readonly (readonly string[])[],
): string {
  const lines = [columns.map(escape).join(",")];
  for (const row of rows) lines.push(columns.map((_, index) => escape(row[index] ?? "")).join(","));
  return lines.join("\r\n");
}

export function selectionCsvName(path: string): string {
  const stem = (path.split("/").pop() ?? "sheet").replace(/\.[^.]+$/, "") || "sheet";
  return `${stem}-selected.csv`;
}
