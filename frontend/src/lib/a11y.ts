// Accessibility helpers for the grid header. Native <button> already responds
// to Enter/Space; we add explicit labels so every column funnel is announced.

export function funnelLabel(column: string): string {
  return `筛选 ${column}`;
}

export function funnelA11yCount(columns: readonly string[]): number {
  return columns.filter((column) => funnelLabel(column).length > 0).length;
}

export function keyboardHint(): string {
  return "Tab 聚焦，Enter 或空格打开筛选";
}

/**
 * What a column header does, in one sentence.
 *
 * The tooltip used to read `number — drag to reorder`: it showed the raw kind instead of
 * the column name, said nothing about sorting (which is what a click does), and led with a
 * word most people never use. Say the name, then the two gestures in the order they matter.
 */
export function headerHint(column: string, kindLabelText?: string): string {
  const kind = kindLabelText ? `（${kindLabelText}）` : "";
  return `${column}${kind} · 点一下排序，拖动可调列顺序`;
}
