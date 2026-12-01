// Copy feedback: range shape plus a session copy count. One entry per
// successful clipboard write.

export interface CopyEntry {
  rows: number;
  cols: number;
}

export function copySummary(entry: CopyEntry, count: number): string {
  return `已复制 ${entry.rows} 行 × ${entry.cols} 列（共第 ${count} 次）`;
}

export function pushCopy(history: readonly CopyEntry[], entry: CopyEntry, limit = 10): CopyEntry[] {
  return [...history, entry].slice(-limit);
}

export function copyCount(history: readonly CopyEntry[]): number {
  return history.length;
}

export function copyHistoryHint(history: readonly CopyEntry[]): string {
  return history.length === 0 ? "尚未复制" : `本次会话已复制 ${history.length} 次`;
}
