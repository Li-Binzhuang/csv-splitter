// CSV of the visible overview table: one row per column, header included.
// Stats numbers come from /stats or /analyze; this only serialises the view.

import type { ColumnRow } from "./columnview.ts";

function cell(value: string | number): string {
  const text = String(value);
  return /[",\n]/.test(text) ? `"${text.replaceAll('"', '""')}"` : text;
}

export function overviewCsv(rows: readonly ColumnRow[]): string {
  const lines = ["name,kind,empty,distinct,sampled,empty_share,unique_share"];
  for (const row of rows) {
    const emptyShare = row.sampled > 0 ? (row.empty / row.sampled).toFixed(4) : "";
    const uniqueShare = row.sampled > 0 ? (row.distinct / row.sampled).toFixed(4) : "";
    lines.push(
      [row.name, row.kind, row.empty, row.distinct, row.sampled, emptyShare, uniqueShare]
        .map(cell)
        .join(","),
    );
  }
  return lines.join("\n");
}

export function overviewCsvName(path: string): string {
  const base = path.split("/").pop()?.replace(/\.csv$/i, "") ?? "overview";
  return `${base}-overview.csv`;
}
