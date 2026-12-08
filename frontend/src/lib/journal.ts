// `/journal` is the undo stack the CLI shares. The view only labels what the
// backend reports: applied operations, redoable ones and the two booleans.

import type { JournalOp } from "./api";

export interface JournalView {
  operations: JournalOp[];
  redo: JournalOp[];
  canUndo: boolean;
  canRedo: boolean;
}

export function operationLines(journal: JournalView): string[] {
  return journal.operations.map((op) => `${op.tag}: ${op.description}`);
}

export function redoLines(journal: JournalView): string[] {
  return journal.redo.map((op) => `${op.tag}: ${op.description}`);
}

/** "3 处改动 · 可撤销 · 1 处可重做" for the panel header. */
export function journalSummary(journal: JournalView): string {
  const parts = [`${journal.operations.length} 处改动`];
  if (journal.canUndo) parts.push("可撤销");
  if (journal.canRedo) parts.push(`${journal.redo.length} 处可重做`);
  return parts.join(" · ");
}

/** The last applied operation, or empty for a clean sheet. */
export function lastOperation(journal: JournalView): string {
  const last = journal.operations.at(-1);
  return last ? last.description : "";
}
