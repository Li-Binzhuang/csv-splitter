// Identify which sheet the favourites dialog is bound to.

export function sheetNameFromPath(path: string): string {
  const leaf = path.split(/[\\/]/).pop() ?? path;
  return leaf === "" ? path : leaf;
}

export function sourceSheetLabel(path: string): string {
  return `当前工作表：${sheetNameFromPath(path)}`;
}

export function sourceSheetCount(path: string): number {
  return sheetNameFromPath(path) === "" ? 0 : 1;
}
