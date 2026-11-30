// Choosing which columns leave the app: the order of the sheet is the order of
// the file, and an all-columns selection keeps the plain export link.

export interface ColumnPick {
  all: boolean;
  columns: string[];
}

export function pickAll(columns: readonly string[]): ColumnPick {
  return { all: true, columns: [...columns] };
}

/** Keep only names that still exist, in the sheet's own order. */
export function normalizePick(columns: readonly string[], chosen: readonly string[]): string[] {
  return columns.filter((column) => chosen.includes(column));
}

export function togglePick(
  columns: readonly string[],
  chosen: readonly string[],
  name: string,
): string[] {
  const next = chosen.includes(name)
    ? chosen.filter((column) => column !== name)
    : [...chosen, name];
  return normalizePick(columns, next);
}

/** The `columns` parameter, or undefined when every column is exported. */
export function columnsParam(columns: readonly string[], chosen: readonly string[]): string | undefined {
  const picked = normalizePick(columns, chosen);
  return picked.length === columns.length || picked.length === 0 ? undefined : picked.join(",");
}

export function pickLabel(columns: readonly string[], chosen: readonly string[]): string {
  const picked = normalizePick(columns, chosen);
  if (picked.length === 0) return "未选择列";
  if (picked.length === columns.length) return `全部 ${columns.length} 列`;
  return `仅导出 ${picked.length} / ${columns.length} 列`;
}
