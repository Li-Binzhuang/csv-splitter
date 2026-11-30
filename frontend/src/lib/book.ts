// `/book` sheet listing: the backend already counted rows/columns; this file
// formats them and summarizes a scan.

export interface SheetSummary {
  name: string;
  path: string;
  bytes?: number;
  rows?: number | null;
  columns?: number | null;
  edits?: number;
  styled?: boolean;
  indexed?: boolean;
}

export interface BookResponse {
  root: string;
  sheets: SheetSummary[];
  hidden: number;
  total: number;
  truncated: boolean;
  unreadable: { path: string; error: string }[];
}

export function formatCount(value: number | null | undefined): string {
  return typeof value === "number" && Number.isFinite(value) ? value.toLocaleString() : "—";
}

export function formatBytes(value: number | undefined): string {
  if (typeof value !== "number" || !Number.isFinite(value) || value <= 0) return "—";
  if (value < 1024) return `${value} B`;
  if (value < 1024 * 1024) return `${(value / 1024).toFixed(1)} kB`;
  return `${(value / (1024 * 1024)).toFixed(1)} MB`;
}

/** "12 sheets · 3 hidden · 1 unreadable" for the panel header. */
export function summarizeBook(book: BookResponse): string {
  const parts = [`${book.sheets.length} sheet(s)`];
  if (book.hidden > 0) parts.push(`${book.hidden} hidden`);
  if (book.truncated) parts.push("truncated");
  if (book.unreadable.length > 0) parts.push(`${book.unreadable.length} unreadable`);
  return parts.join(" · ");
}
