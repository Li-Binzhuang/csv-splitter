// "Only this column": hide every other column in the presentation layer, and
// restore them all with one click. The data and the backend stay untouched.

export function focusColumn(columns: readonly string[], name: string): string[] {
  if (!columns.includes(name)) return [];
  return columns.filter((column) => column !== name);
}

export function hiddenByFocus(columns: readonly string[], visible: readonly string[]): string[] {
  return columns.filter((column) => !visible.includes(column));
}

export function focusLabel(columns: readonly string[], name: string): string {
  const others = Math.max(0, columns.length - 1);
  return others === 0 ? `只看 ${name}` : `只看 ${name}（隐藏其他 ${others} 列）`;
}

export function restoreLabel(hidden: readonly string[]): string {
  return hidden.length === 0 ? "显示全部列" : `显示全部列（恢复 ${hidden.length} 列）`;
}
