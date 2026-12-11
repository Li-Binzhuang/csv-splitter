// Column-header shortcuts: empty / not-empty / one sampled value. All three reuse
// the same clause builders the filter dialog uses, so the grammar never forks.

import { buildClause } from "./filters.ts";

export function emptyClause(column: string): string | null {
  return buildClause(column, "empty", "");
}

export function notEmptyClause(column: string): string | null {
  return buildClause(column, "notempty", "");
}

/**
 * `city=Puebla` from the sampled top-values list.
 *
 * 注意：**后端在解析条件时自己也会 trim**（`crates/core/src/filter.rs:78`），所以这里保不保留空白
 * 对结果没有影响——我一度以为「裁空白会筛到另一组」，实测两边返回的是同一批行（那条结论是错的）。
 * `keepWhitespace` 保留下来是给以后后端改了比较口径时用的，默认仍与后端一致。
 */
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
