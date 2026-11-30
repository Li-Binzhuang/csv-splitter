// Duplicate values for one column: the backend group-by returns value+count;
// picking the ones with count>1 is a selection, not a new computation.

export const DUPLICATE_LIMIT = 8;

export function duplicateValues(
  rows: readonly (readonly string[])[],
  limit = DUPLICATE_LIMIT,
): { value: string; count: number }[] {
  return rows
    .map((row) => ({ value: row[0] ?? "", count: Number(row[1] ?? "0") }))
    .filter((entry) => entry.value !== "" && entry.value.includes("|") === false && entry.count > 1)
    .slice(0, Math.max(1, limit));
}

export function duplicateClauses(column: string, values: readonly string[]): string[] {
  return values.map((value) => `${column}=${value}`);
}

export function duplicateHint(count: number): string {
  if (count === 0) return "本列没有重复值";
  return `已筛出 ${count} 个重复取值（其余取值隐藏）`;
}
