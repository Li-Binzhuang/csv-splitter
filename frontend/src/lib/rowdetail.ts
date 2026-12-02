// Row detail: the whole row as 列名 → 值 pairs, in the order the user sees.
// It reads the already-loaded window; no extra request, no expression.

export interface DetailField {
  column: string;
  value: string;
}

export function rowDetail(
  order: readonly string[],
  visible: readonly string[],
  row: readonly string[] | undefined,
  sourceColumns: readonly string[],
): DetailField[] {
  const fields: DetailField[] = [];
  for (const column of order) {
    if (!visible.includes(column)) continue;
    const original = sourceColumns.indexOf(column);
    fields.push({ column, value: row?.[original] ?? "" });
  }
  return fields;
}

/** "第 42 行 · 7 列 · 1 个空值" — the panel header. */
export function detailSummary(rowNumber: number, fields: readonly DetailField[]): string {
  const empties = fields.filter((field) => field.value.trim() === "").length;
  const row = `${rowNumber + 1}`.toLocaleString();
  return empties === 0
    ? `第 ${row} 行 · ${fields.length} 列`
    : `第 ${row} 行 · ${fields.length} 列 · ${empties} 个空值`;
}

export function copyableRow(fields: readonly DetailField[]): string {
  return fields.map((field) => field.value).join("\t");
}
