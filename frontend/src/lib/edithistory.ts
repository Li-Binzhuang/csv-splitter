// Recent successful cell writes for the current session, newest last. Separate
// from the shared backend journal: this is a local hint, never an undo source.

export interface EditEntry {
  address: string;
  text: string;
  at: string;
}

export const EDIT_HISTORY_LIMIT = 5;

export function pushEdit(
  history: readonly EditEntry[],
  entry: EditEntry,
  limit = EDIT_HISTORY_LIMIT,
): EditEntry[] {
  return [...history, entry].slice(-limit);
}

export function editSummary(history: readonly EditEntry[]): string {
  return `最近 ${history.length} 次单元格写入`;
}

export function editLines(history: readonly EditEntry[]): string[] {
  return history.map((entry) => `${entry.at} ${entry.address} ← ${entry.text}`);
}
