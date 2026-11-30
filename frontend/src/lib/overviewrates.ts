// One line per visible column: empty count, sampled rows and the empty share.
// The numbers are already loaded from /stats; this only formats them.

import type { ColumnRow } from "./columnview.ts";

export function emptyRateLine(row: ColumnRow): string {
  const share = row.sampled > 0 ? `${((row.empty / row.sampled) * 100).toFixed(2)}%` : "—";
  return `${row.name}\t${row.empty}\t${row.sampled}\t${share}`;
}

export function emptyRatesText(rows: readonly ColumnRow[]): string {
  return rows.map(emptyRateLine).join("\n");
}

export function emptyRatesLabel(count: number): string {
  return `复制空值率（${count} 列）`;
}
