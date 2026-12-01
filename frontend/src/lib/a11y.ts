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
