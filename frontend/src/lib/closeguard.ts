// Closing a tab throws away whatever the table was still holding: a previewed edit that
// was never written. Edits already in the journal stay on disk, so closing those is safe
// and quiet. The distinction has to be visible before the click, not after.

export interface CloseFacts {
  /** The file name as the tab shows it. */
  name: string;
  /** Previewed, not yet applied. */
  staged: number;
}

export interface CloseGuard {
  ask: boolean;
  question: string;
  confirm: string;
  /** What survives if the tab is closed. */
  keeps: string;
}

export function closeGuard(facts: CloseFacts): CloseGuard {
  if (facts.staged <= 0) {
    return { ask: false, question: "", confirm: "", keeps: "" };
  }
  const n = facts.staged;
  return {
    ask: true,
    question: `「${facts.name}」还有 ${n} 处改动没有提交，关掉标签会丢掉它们。`,
    confirm: "丢弃并关闭",
    // Say the reassuring half too: a journaled edit is on disk, not in the tab.
    keeps: "已经提交过的改动都写进文件了，不会因为关标签而消失。",
  };
}
