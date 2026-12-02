// Visual grammar: the UI collects column/operator/value and sort keys, and this
// module turns them into the strings the backend already understands. Users never
// type an expression.

import { operatorsFor, type Operator } from "./filters.ts";

export type SortDir = "asc" | "desc";

export interface SortKey {
  column: string;
  dir: SortDir;
}

export function operatorOptions(kind: string | undefined): Operator[] {
  return operatorsFor(kind);
}

/** "amount desc, city asc" -> "amount:desc,city:asc"; empty key list -> "". */
export function sortOrder(keys: SortKey[]): string {
  return keys
    .filter((key) => key.column.trim() !== "")
    .map((key) => `${key.column}:${key.dir}`)
    .join(",");
}

export function sortKeysFrom(order: string): SortKey[] {
  return order
    .split(",")
    .map((item) => item.trim())
    .filter((item) => item !== "")
    .map((item) => {
      const [column, dir] = item.split(":");
      const direction: SortDir = dir?.trim().toLowerCase() === "desc" ? "desc" : "asc";
      return { column: column.trim(), dir: direction };
    })
    .filter((key) => key.column !== "");
}

/** Add or replace a column's key; keeps the previous order for other columns. */
export function withSortKey(keys: SortKey[], next: SortKey): SortKey[] {
  const rest = keys.filter((key) => key.column !== next.column);
  return [...rest, next];
}

export function withoutSortKey(keys: SortKey[], column: string): SortKey[] {
  return keys.filter((key) => key.column !== column);
}

/** `asc`/`desc` are ours; the user reads 升序/降序. */
export function sortDirLabel(dir: SortDir): string {
  return dir === "desc" ? "降序" : "升序";
}

export function sortSummary(keys: SortKey[]): string {
  if (keys.length === 0) return "还没有排序";
  return keys.map((key) => `${key.column} ${sortDirLabel(key.dir)}`).join("，");
}

/** Human sentence for a dialog preview, e.g. "amount ≥ 1000". */
export function clausePreview(column: string, op: Operator, value: string): string {
  if (!op.needsValue) return `${column} ${op.label}`;
  return `${column} ${op.label} ${value.trim() === "" ? "…" : value.trim()}`;
}
