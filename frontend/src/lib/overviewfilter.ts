// Two quick ways to cut the column overview down: "show only columns with
// empties" (data quality) and "show only numeric columns" (aggregate work).

export interface OverviewRow {
  name: string;
  kind: string;
  empty: number;
}

export interface OverviewFilter {
  emptyOnly: boolean;
  numericOnly: boolean;
}

export const NO_FILTER: OverviewFilter = { emptyOnly: false, numericOnly: false };

export function isNumericKind(kind: string): boolean {
  const value = kind.toLowerCase();
  return value === "number" || value === "numeric" || value === "integer" || value === "float";
}

export function applyOverviewFilter<T extends OverviewRow>(rows: readonly T[], filter: OverviewFilter): T[] {
  return rows.filter((row) => {
    if (filter.emptyOnly && row.empty <= 0) return false;
    if (filter.numericOnly && !isNumericKind(row.kind)) return false;
    return true;
  });
}

export function filterLabel(filter: OverviewFilter): string {
  const parts: string[] = [];
  if (filter.emptyOnly) parts.push("有空值");
  if (filter.numericOnly) parts.push("数值列");
  return parts.length === 0 ? "全部列" : parts.join(" · ");
}

export function activeFilters(filter: OverviewFilter): number {
  return (filter.emptyOnly ? 1 : 0) + (filter.numericOnly ? 1 : 0);
}
