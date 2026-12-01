// Esc feedback while a cell is being edited: nothing is written, and the
// session count makes repeated cancels visible.

export function cancelNotice(): string {
  return "已取消编辑，未写入任何内容";
}

export function cancelSummary(count: number): string {
  return count === 0 ? "未取消过编辑" : `已取消 ${count} 次编辑`;
}

export function bumpCancel(count: number): number {
  return count + 1;
}
