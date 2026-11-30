// Chart click → grid filter. The clause uses the same `column=value` grammar as
// the filter chips, so the backend receives one ordinary clause.

import { buildClause } from "./filters.ts";

export function drillClause(column: string, value: string): string | null {
  if (!column.trim() || !value.trim()) return null;
  // `|` separates clauses on the wire; a category containing it cannot be one token.
  if (value.includes("|")) return null;
  return buildClause(column, "=", value);
}

export function drillMessage(column: string, value: string): string {
  return `已按 ${column} = ${value} 筛选（点击筛选条可清除）`;
}
