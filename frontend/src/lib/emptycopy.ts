// Copy a column's empty count and its share of the sampled rows. The numbers are
// the backend's sample; this file only formats and divides them for display.

import type { ColumnRow } from "./columnview.ts";

export function emptyShare(empty: number, sampled: number): number | null {
  if (sampled <= 0) return null;
  return (Math.max(0, empty) / sampled) * 100;
}

export function shareText(empty: number, sampled: number): string {
  const share = emptyShare(empty, sampled);
  if (share === null) return "—";
  return `${share.toFixed(2)}%`;
}

export function emptyCopyText(row: ColumnRow, sampled: number): string {
  return `${row.name}\t${row.empty}\t${shareText(row.empty, sampled)}`;
}

export function emptyCopyLabel(row: ColumnRow): string {
  return `复制空值（${row.empty}）`;
}
