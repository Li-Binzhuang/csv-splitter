// ARIA sort state for column headers, derived from the backend order string
// ("amount:desc,city:asc"). Only the leading direction is honoured per column.

export type AriaSort = "ascending" | "descending" | "none";

export function sortKeys(order: string): { column: string; direction: "asc" | "desc" }[] {
  return order
    .split(",")
    .map((part) => part.trim())
    .filter(Boolean)
    .map((part) => {
      const [column, rawDirection] = part.split(":").map((value) => value.trim());
      return { column: column ?? "", direction: rawDirection === "desc" ? ("desc" as const) : ("asc" as const) };
    })
    .filter((key) => key.column !== "");
}

export function ariaSortFor(column: string, order: string): AriaSort {
  const key = sortKeys(order).find((entry) => entry.column === column);
  if (!key) return "none";
  return key.direction === "desc" ? "descending" : "ascending";
}

export function ariaSortCount(order: string): number {
  return sortKeys(order).length;
}
