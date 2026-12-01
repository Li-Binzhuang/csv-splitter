// Recently visited rows: each successful jump is remembered as a zero-based
// row; clicking a chip jumps back through the same parser.

export interface JumpEntry {
  row: number;
  label: string;
}

export const JUMP_HISTORY_LIMIT = 6;

export function pushJump(history: readonly JumpEntry[], row: number, label?: string): JumpEntry[] {
  const entry = { row, label: label ?? `行 ${row + 1}` };
  return [...history.filter((item) => item.row !== row), entry].slice(-JUMP_HISTORY_LIMIT);
}

export function jumpLabel(entry: JumpEntry): string {
  return entry.label;
}

export function jumpSummary(history: readonly JumpEntry[]): string {
  return history.length === 0 ? "无跳转记录" : `最近 ${history.length} 次跳转`;
}

/** Notice after clearing; the history length becomes zero. */
export function clearJumpNotice(count: number): string {
  return count === 0 ? "无跳转记录可清除" : `已清除 ${count} 条跳转记录`;
}

export function clearJump(_history: readonly JumpEntry[]): JumpEntry[] {
  return [];
}
