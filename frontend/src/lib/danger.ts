// Dangerous clicks used to just happen. Each one now says what it will destroy, in the same
// shape everywhere, so "确认" always means the same kind of thing.

export type DangerAction = "delete-row" | "clear-rules" | "clear-notes" | "delete-view";

export interface DangerPrompt {
  /** The card/row being destroyed, in the user's words. */
  question: string;
  confirm: string;
  /** What can be recovered afterwards, and what cannot. */
  recovery: string;
}

const LABELS: Record<DangerAction, { verb: string; recovery: string; confirm: string }> = {
  "delete-row": {
    verb: "删除第 {n} 行（{cols} 列的值一起没）",
    // Row deletes go through the journal, so "撤销" is a real one-click undo.
    recovery: "删除会记进日志，可以用「撤销」恢复。",
    confirm: "确认删除",
  },
  "clear-rules": {
    verb: "清除全部 {n} 条条件格式规则",
    recovery: "只影响显示颜色，数据不动；清掉后要重新添加。",
    confirm: "确认清除",
  },
  "clear-notes": {
    verb: "清除全部 {n} 条批注",
    recovery: "批注只存在这台浏览器，清掉后找不回来。",
    confirm: "确认清除",
  },
  "delete-view": {
    verb: "删除视图「{n}」",
    recovery: "只删这份筛选/排序记录，数据不动。",
    confirm: "确认删除",
  },
};

export function dangerPrompt(
  action: DangerAction,
  subject: string | number,
  extra?: { cols?: number },
): DangerPrompt {
  const entry = LABELS[action];
  const text = entry.verb.replace("{n}", String(subject)).replace("{cols}", String(extra?.cols ?? 0));
  return { question: `${text}？`, confirm: entry.confirm, recovery: entry.recovery };
}

/** True when the action can be undone with the journal's single undo. */
export function dangerUndoable(action: DangerAction): boolean {
  return action === "delete-row";
}
