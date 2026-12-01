// Confirmation text for clearing both manual column widths and the manual row
// height. Two independent view settings, never data.

export const SIZE_RESET_ITEMS = ["列宽回到自适应", "行高回到自动"] as const;

export function sizeResetSummary(): string {
  return `将重置 ${SIZE_RESET_ITEMS.length} 项尺寸设置`;
}

export function sizeResetConfirm(): string {
  return `${sizeResetSummary()}，数据与 undo 历史不受影响。`;
}

export function sizeResetDone(): string {
  return `已重置 ${SIZE_RESET_ITEMS.length} 项尺寸设置`;
}
