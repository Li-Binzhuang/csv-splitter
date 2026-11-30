// Two quick ways to cut the column overview down: "show only columns with
// empties" (data quality) and "show only numeric columns" (aggregate work).

export interface OverviewRow {
  name: string;
  kind: string;
  empty: number;
  distinct?: number;
  sampled?: number;
}

/** Distinct values at or below this are "low cardinality" (group/filter fodder). */
export const LOW_DISTINCT_MAX = 10;

export interface OverviewFilter {
  emptyOnly: boolean;
  numericOnly: boolean;
  lowDistinct?: boolean;
  highDistinct?: boolean;
  mostlyEmpty?: boolean;
  constant?: boolean;
  hasDuplicates?: boolean;
}

/** At or above this share the column is "almost empty". */
export const MOSTLY_EMPTY_SHARE = 0.5;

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
    if (filter.constant && (row.distinct ?? 0) !== 1) return false;
    if (filter.hasDuplicates) {
      const sampled = row.sampled ?? 0;
      const distinct = row.distinct ?? 0;
      if (sampled <= 0 || distinct >= sampled) return false;
    }
    if (filter.mostlyEmpty) {
      const sampled = row.sampled ?? 0;
      if (sampled <= 0 || row.empty / sampled < MOSTLY_EMPTY_SHARE) return false;
    }
    return true;
  });
}

export function filterLabel(filter: OverviewFilter): string {
  const parts: string[] = [];
  if (filter.emptyOnly) parts.push("有空值");
  if (filter.numericOnly) parts.push("数值列");
  if (filter.lowDistinct) parts.push("低唯一");
  if (filter.highDistinct) parts.push("高唯一");
  if (filter.mostlyEmpty) parts.push("几乎为空");
  if (filter.constant) parts.push("常量列");
  if (filter.hasDuplicates) parts.push("有重复值");
  return parts.length === 0 ? "全部列" : parts.join(" · ");
}

export function activeFilters(filter: OverviewFilter): number {
  return (
    (filter.emptyOnly ? 1 : 0) +
    (filter.numericOnly ? 1 : 0) +
    (filter.lowDistinct ? 1 : 0) +
    (filter.highDistinct ? 1 : 0) +
    (filter.mostlyEmpty ? 1 : 0) +
    (filter.constant ? 1 : 0) +
    (filter.hasDuplicates ? 1 : 0)
  );
}
