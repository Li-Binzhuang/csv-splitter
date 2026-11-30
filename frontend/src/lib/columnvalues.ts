// Distinct values for a column, as the backend groups them. The browser asks
// /groupby for value+count and copies the result; it never scans the sheet.

export const VALUE_COPY_LIMIT = 100;
export const FREQUENCY_LIMIT = 10;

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

/** The backend orders by count; this only takes the first N rows it returned. */
export function frequencyCopyText(rows: readonly (readonly string[])[], limit = FREQUENCY_LIMIT): string {
  return valuesCopyText(rows.slice(0, Math.max(1, limit)));
}

export function frequencyLabel(count: number): string {
  return count === 0 ? "复制频次前 10" : `复制频次前 10（${Math.min(count, FREQUENCY_LIMIT)}）`;
}

export function frequencyHint(count: number): string {
  return count === 0 ? "本列没有可排序的频次" : `已取频次最高的 ${Math.min(count, FREQUENCY_LIMIT)} 个值`;
}
