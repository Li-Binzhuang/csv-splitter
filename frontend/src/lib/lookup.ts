// Cross-sheet lookup defaults: a derived output name and simple guards.

export function lookupOutputName(path: string): string {
  const base = path.split("/").pop() ?? "sheet.csv";
  const stem = base.replace(/\.[^.]+$/, "");
  return `${stem}-lookup.csv`;
}

export function lookupReady(targetKey: string, source: string, sourceKey: string, take: readonly string[]): boolean {
  return Boolean(targetKey && source && sourceKey && take.length > 0);
}

export function lookupHint(take: readonly string[]): string {
  if (take.length === 0) return "至少选择一列带过来";
  return `从源表带过来 ${take.length} 列（匹配不到显示 #N/A）`;
}
