// Export cell notes as CSV. Notes live only in the browser, so this is a
// client-side file built from the same entries the panel shows.

import { parseAddress } from "./grid.ts";
import type { CommentEntry } from "./commentlist.ts";

export function commentCsvName(path: string): string {
  const stem = (path.split("/").pop() ?? "sheet").replace(/\.[^.]+$/, "") || "sheet";
  return `${stem}-comments.csv`;
}

function escape(value: string): string {
  if (/[",\n\r]/.test(value)) return `"${value.replace(/"/g, '""')}"`;
  return value;
}

export function buildCommentCsv(
  entries: readonly CommentEntry[],
  columns: readonly string[],
): string {
  const lines = ["地址,列,行号,批注"];
  for (const entry of entries) {
    const column = columns[entry.col] ?? "";
    const row = parseAddress(entry.address)?.row;
    lines.push(
      [entry.address, column, row === undefined ? "" : String(row + 1), entry.text]
        .map(escape)
        .join(","),
    );
  }
  return lines.join("\r\n");
}
