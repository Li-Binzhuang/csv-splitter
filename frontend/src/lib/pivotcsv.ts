// Export the summary the backend just computed. This assembles already-fetched
// cells into CSV text; no aggregation happens in the browser.

export function csvCell(value: string): string {
  if (value.includes('"') || value.includes(",") || value.includes("\n") || value.includes("\r")) {
    return `"${value.replace(/"/g, '""')}"`;
  }
  return value;
}

export function buildCsv(columns: readonly string[], rows: readonly string[][]): string {
  const header = columns.map(csvCell).join(",");
  const body = rows.map((row) => row.map(csvCell).join(","));
  return [header, ...body].join("\n") + "\n";
}

export function summaryFilename(path: string): string {
  const base = path.split("/").pop() ?? "summary";
  return base.replace(/\.(csv|tsv)$/i, "") + ".summary.csv";
}

export function summaryLabel(rows: number, columns: number): string {
  return `${rows.toLocaleString()} row(s) × ${columns.toLocaleString()} column(s)`;
}
