// Copy a column's sampled top values as two tab-separated columns, ready to
// paste back into a sheet. The values/counts are exactly what /stats returned.

import type { ColumnRow } from "./columnview.ts";

export const TOP_COPY_LIMIT = 8;

export function topCopyText(row: ColumnRow, limit = TOP_COPY_LIMIT): string {
  if (row.top.length === 0) return "";
  return row.top
    .filter(([value]) => value !== "")
    .slice(0, Math.max(1, limit))
    .map(([value, count]) => `${value}\t${count}`)
    .join("\n");
}

export function copyTopLabel(row: ColumnRow): string {
  const count = row.top.filter(([value]) => value !== "").length;
  return count === 0 ? "复制 top 值" : `复制 top 值 (${Math.min(count, TOP_COPY_LIMIT)})`;
}
