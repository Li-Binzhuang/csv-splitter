// Clipboard helpers for a column: its name, and the clauses the current filter
// applies to it. No values are computed here; clauses come from the sheet query.

import { parseClause } from "./filterchips.ts";

export function columnNameText(column: string): string {
  return column.trim();
}

export function clausesForColumn(where: string, column: string): string[] {
  return where
    .split("|")
    .map((part) => part.trim())
    .filter((part) => part !== "")
    .filter((part) => parseClause(part)?.column === column);
}

/** Drop every clause that belongs to this column; the rest keep their order. */
export function clausesWithoutColumn(clauses: readonly string[], column: string): string[] {
  return clauses.filter((clause) => parseClause(clause.trim())?.column !== column);
}

export function withoutColumn(where: string, column: string): string {
  return clausesWithoutColumn(where.split("|").map((part) => part.trim()).filter(Boolean), column).join(" | ");
}

export function columnFilterText(where: string, column: string): string {
  return clausesForColumn(where, column).join(" | ");
}

export function copyHint(where: string, column: string): string {
  const clauses = clausesForColumn(where, column);
  return clauses.length === 0 ? "本列当前无筛选" : `${clauses.length} 条筛选条件`;
}
