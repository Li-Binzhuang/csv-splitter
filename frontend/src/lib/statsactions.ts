// Column-overview shortcuts: the same clauses the filter menu builds, exposed as
// per-row buttons so a column's empties or order are one click away.

import { emptyClause } from "./columnmenu.ts";

export interface ColumnFact {
  name: string;
  empty: number;
  exact: boolean;
}

/** A column can only be filtered to empties when the sample saw at least one. */
export function canFilterEmpty(row: ColumnFact): boolean {
  return row.empty > 0;
}

export function emptyActionLabel(row: ColumnFact): string {
  if (!canFilterEmpty(row)) return "无空值";
  return row.exact ? `筛空值（${row.empty}）` : `筛空值（≈${row.empty}）`;
}

export function emptyOpFor(row: ColumnFact): string | null {
  return canFilterEmpty(row) ? emptyClause(row.name) : null;
}

export function sortOpFor(column: string): string {
  return `${column}:asc`;
}
