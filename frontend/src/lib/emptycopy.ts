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

/** Columns with no empty cells in the current sample, in sheet order. */
export function nonEmptyColumns(rows: readonly ColumnRow[]): string[] {
  return rows.filter((row) => row.empty === 0).map((row) => row.name);
}

export function nonEmptyCopyText(rows: readonly ColumnRow[]): string {
  return nonEmptyColumns(rows).join(", ");
}

export function nonEmptyCopyLabel(rows: readonly ColumnRow[]): string {
  return `复制非空列清单（${nonEmptyColumns(rows).length}）`;
}

/** Columns with empties in the sample, with their counts, in sheet order. */
export function emptyColumns(rows: readonly ColumnRow[]): { name: string; empty: number }[] {
  return rows.filter((row) => row.empty > 0).map((row) => ({ name: row.name, empty: row.empty }));
}

export function emptyColumnsCopyText(rows: readonly ColumnRow[]): string {
  return emptyColumns(rows).map((entry) => `${entry.name}\t${entry.empty}`).join("\n");
}

export function emptyColumnsCopyLabel(rows: readonly ColumnRow[]): string {
  return `复制空值列清单（${emptyColumns(rows).length}）`;
}
