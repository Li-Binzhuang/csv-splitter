// Column-header shortcuts: empty / not-empty / one sampled value. All three reuse
// the same clause builders the filter dialog uses, so the grammar never forks.

import { buildClause } from "./filters.ts";

export function emptyClause(column: string): string | null {
  return buildClause(column, "empty", "");
}

export function notEmptyClause(column: string): string | null {
  return buildClause(column, "notempty", "");
}

/** `city=Puebla` from the sampled top-values list. */
export function valueClause(column: string, value: string, keepWhitespace = false): string | null {
  return buildClause(column, "=", value, keepWhitespace);
}

export interface QuickValue {
  value: string;
  count: number;
}

/** Top values from `/stats` for one column, capped and de-duplicated. */
export function quickValues(
  top: [string, number][],
  limit = 8,
): QuickValue[] {
  return top
    .filter(([value]) => value !== "")
    .slice(0, limit)
    .map(([value, count]) => ({ value, count }));
}
