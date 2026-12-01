// One action to return the grid to its default view: filters, sorting, hidden
// columns, manual widths and manual row height. Data and journal are untouched.

export interface ResetItem {
  key: "filters" | "order" | "hidden" | "widths" | "height";
  label: string;
}

export const VIEW_RESET_ITEMS: ResetItem[] = [
  { key: "filters", label: "清除全部筛选" },
  { key: "order", label: "清除排序" },
  { key: "hidden", label: "恢复隐藏列" },
  { key: "widths", label: "列宽回到自适应" },
  { key: "height", label: "行高回到自动" },
];

export function resetSummary(): string {
  return `已重置 ${VIEW_RESET_ITEMS.length} 项视图设置`;
}

export function resetConfirm(): string {
  return `将重置 ${VIEW_RESET_ITEMS.length} 项视图设置，数据与 undo 历史不受影响。`;
}
