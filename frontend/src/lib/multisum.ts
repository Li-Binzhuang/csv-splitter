// Multi-sheet summary defaults: the merged working file and a stable name.

export function summaryFileName(files: readonly string[]): string {
  return files.length > 1 ? "multi-summary.csv" : "summary.csv";
}

export function defaultSummaryFiles(files: readonly string[]): string[] {
  return files.filter((name) => /\.csv$/i.test(name)).slice(0, 5);
}

export function summaryReady(files: readonly string[], group: readonly string[], value: string): boolean {
  return files.length >= 2 && group.length > 0 && value.trim() !== "";
}

export function totalOf(rows: readonly (readonly string[])[]): number {
  let total = 0;
  for (const row of rows) {
    const last = Number(row[row.length - 1] ?? "");
    if (Number.isFinite(last)) total += last;
  }
  return total;
}

export function summaryMessage(mergedRows: number, groupRows: number): string {
  return `合并 ${mergedRows.toLocaleString()} 行 → 汇总 ${groupRows} 组`;
}
