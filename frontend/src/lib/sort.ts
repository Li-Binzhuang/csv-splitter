// Header-click sort state: none -> asc -> desc -> none. The backend owns the
// ordering (order=col:asc / col:desc); this file only tracks the cycle string.

export interface SortState {
  column: string;
  direction: "asc" | "desc";
}

export function nextSort(current: SortState | null, column: string): SortState | null {
  if (!current || current.column !== column) return { column, direction: "asc" };
  if (current.direction === "asc") return { column, direction: "desc" };
  return null;
}

/** `order=` value for /rows; empty string means "no ordering". */
export function orderFor(sort: SortState | null): string {
  if (!sort) return "";
  return `${sort.column}:${sort.direction}`;
}

/** Parse an `order=` string back into the single-column state we render arrows for. */
export function sortFromOrder(order: string): SortState | null {
  const first = order.split(",")[0]?.trim() ?? "";
  if (!first) return null;
  const [column, direction] = first.split(":");
  if (!column) return null;
  return { column, direction: direction === "desc" ? "desc" : "asc" };
}

export function sortArrow(sort: SortState | null, column: string): string {
  if (!sort || sort.column !== column) return "";
  return sort.direction === "asc" ? " ▲" : " ▼";
}

/** Menu labels: sort this column directly, without cycling through the header. */
export function sortOrderFor(column: string, direction: "asc" | "desc"): string {
  return orderFor({ column, direction });
}

export function sortLabel(direction: "asc" | "desc"): string {
  return direction === "asc" ? "按本列升序" : "按本列降序";
}
