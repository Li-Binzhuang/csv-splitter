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

/**
 * True when the action can be undone with the journal's single undo.
 *
 * 只允许对**真机测过「撤销后数据确实回来」**的动作返回 `true`：确认框里那句「可以用撤销恢复」是给用户的承诺，
 * 没有证据的 `true` 就是一句假话。证据放在 `docs/ERROR_RECOVERY_AUDIT.md`，`UNDO_EVIDENCE` 指向它，
 * 并有测试检查「每个 `true` 都有对应的证据段落」。
 */
export function dangerUndoable(action: DangerAction): boolean {
  return action === "delete-row";
}

/** 每个可撤销动作的证据锚点：文档里必须真的出现这句话。 */
export const UNDO_EVIDENCE: Partial<Record<DangerAction, string>> = {
  "delete-row": "承诺成立",
};
