// Distinct values for a column, as the backend groups them. The browser asks
// /groupby for value+count and copies the result; it never scans the sheet.

export const VALUE_COPY_LIMIT = 100;

export function valuesCopyText(rows: readonly (readonly string[])[]): string {
  return rows
    .map((row) => [row[0] ?? "", row[1] ?? ""].join("\t"))
    .filter((line) => line !== "\t")
    .join("\n");
}

export function valuesCopyLabel(count: number): string {
  if (count === 0) return "复制本列取值";
  return `复制本列取值 (${count})`;
}

export function valuesCopyHint(count: number, limit = VALUE_COPY_LIMIT): string {
  if (count === 0) return "没有可复制的取值";
  if (count >= limit) return `已取前 ${limit} 个不同值（按后端分组顺序）`;
  return `${count} 个不同值`;
}
