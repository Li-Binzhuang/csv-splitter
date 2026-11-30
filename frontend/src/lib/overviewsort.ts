// Sorting the column overview: the rows are already loaded, so ordering them is
// a pure view concern. Clicking the same key flips the direction.

export type OverviewKey = "name" | "empty" | "emptyRate" | "distinct" | "sampled";
export type SortDirection = "asc" | "desc";

export interface SortableRow {
  name: string;
  empty: number;
  distinct: number;
  sampled: number;
}

export interface OverviewSort {
  key: OverviewKey;
  direction: SortDirection;
}

export function nextSort(current: OverviewSort | null, key: OverviewKey): OverviewSort {
  if (current && current.key === key) {
    return { key, direction: current.direction === "asc" ? "desc" : "asc" };
  }
  return { key, direction: "asc" };
}

export function sortRows<T extends SortableRow>(rows: readonly T[], sort: OverviewSort | null): T[] {
  if (!sort) return [...rows];
  const factor = sort.direction === "asc" ? 1 : -1;
  return [...rows].sort((a, b) => {
    if (sort.key === "name") return a.name.localeCompare(b.name) * factor;
    if (sort.key === "emptyRate") {
      const left = a.sampled > 0 ? a.empty / a.sampled : 0;
      const right = b.sampled > 0 ? b.empty / b.sampled : 0;
      return (left - right) * factor;
    }
    return (a[sort.key] - b[sort.key]) * factor;
  });
}

export function sortMarker(sort: OverviewSort | null, key: OverviewKey): string {
  if (!sort || sort.key !== key) return "";
  return sort.direction === "asc" ? " ▲" : " ▼";
}
