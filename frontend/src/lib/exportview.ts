// The export preview asks the backend for JSON rows with a small limit, so a user
// can see the exact shape of the file before downloading it.

export type ExportRow = Record<string, string>;

/** Header + tab-separated cells for the first rows, capped for the strip. */
export function previewLines(rows: ExportRow[], maxRows = 5): string[] {
  if (rows.length === 0) return [];
  const columns = Object.keys(rows[0]);
  const header = columns.join("\t");
  const body = rows
    .slice(0, maxRows)
    .map((row) => columns.map((column) => row[column] ?? "").join("\t"));
  return [header, ...body];
}

/** "100 rows previewed · 3 columns · limit 100" */
export function previewSummary(rows: ExportRow[], limit: number): string {
  const columns = rows.length > 0 ? Object.keys(rows[0]).length : 0;
  return `${rows.length} row(s) previewed · ${columns} column(s) · limit ${limit}`;
}

/** True when the preview hit the limit, so the file is bigger than what we showed. */
export function previewTruncated(rows: ExportRow[], limit: number): boolean {
  return rows.length >= limit;
}
