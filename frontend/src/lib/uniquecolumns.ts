// Columns that hold more than one distinct value in the sample: the ones worth
// grouping or filtering on. Counts come from /stats; this only lists them.

import type { ColumnRow } from "./columnview.ts";

export function uniqueColumns(rows: readonly ColumnRow[]): { name: string; distinct: number }[] {
  return rows
    .filter((row) => row.distinct > 1)
    .map((row) => ({ name: row.name, distinct: row.distinct }));
}

export function uniqueColumnsCopyText(rows: readonly ColumnRow[]): string {
  return uniqueColumns(rows)
    .map((entry) => `${entry.name}\t${entry.distinct}`)
    .join("\n");
}

export function uniqueColumnsCopyLabel(rows: readonly ColumnRow[]): string {
  return `复制唯一值列清单（${uniqueColumns(rows).length}）`;
}
