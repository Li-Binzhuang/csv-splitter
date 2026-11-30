// Two quick ways to cut the column overview down: "show only columns with
// empties" (data quality) and "show only numeric columns" (aggregate work).

export interface OverviewRow {
  name: string;
  kind: string;
  empty: number;
  distinct?: number;
}

/** Distinct values at or below this are "low cardinality" (group/filter fodder). */
export const LOW_DISTINCT_MAX = 10;

export interface OverviewFilter {
  emptyOnly: boolean;
  numericOnly: boolean;
  lowDistinct?: boolean;
  highDistinct?: boolean;
}

export const NO_FILTER: OverviewFilter = {
  emptyOnly: false,
  numericOnly: false,
  lowDistinct: false,
  highDistinct: false,
};

export function isNumericKind(kind: string): boolean {
  const value = kind.toLowerCase();
  return value === "number" || value === "numeric" || value === "integer" || value === "float";
}

export function applyOverviewFilter<T extends OverviewRow>(rows: readonly T[], filter: OverviewFilter): T[] {
  return rows.filter((row) => {
    if (filter.emptyOnly && row.empty <= 0) return false;
    if (filter.numericOnly && !isNumericKind(row.kind)) return false;
    if (filter.lowDistinct && (row.distinct ?? 0) > LOW_DISTINCT_MAX) return false;
    if (filter.highDistinct && (row.distinct ?? 0) <= LOW_DISTINCT_MAX) return false;
    return true;
  });
}

export function filterLabel(filter: OverviewFilter): string {
  const parts: string[] = [];
  if (filter.emptyOnly) parts.push("有空值");
  if (filter.numericOnly) parts.push("数值列");
  if (filter.lowDistinct) parts.push("低唯一");
  if (filter.highDistinct) parts.push("高唯一");
  return parts.length === 0 ? "全部列" : parts.join(" · ");
}

export function activeFilters(filter: OverviewFilter): number {
  return (
    (filter.emptyOnly ? 1 : 0) +
    (filter.numericOnly ? 1 : 0) +
    (filter.lowDistinct ? 1 : 0) +
    (filter.highDistinct ? 1 : 0)
  );
}
