// Three different clicks can throw work away, and they were written at three different
// times: deleting a row, clearing the conditional-format rules, closing a tab. Two of them
// had grown a second, older guard that then swallowed the new one (R1550). This file is the
// index: one entry per guard, naming where it lives, so a fourth path cannot be added
// quietly and a duplicate can be spotted by reading one screen.

export interface GuardPath {
  id: "delete-row" | "clear-rules" | "close-tab";
  /** File that owns the question and the confirm button. */
  module: string;
  /** The function whose answer decides whether the dialog appears. */
  decides: string;
  /** What the user sees before the click when the guard is silent. */
  silent: string;
  /** The words the help uses for this action. */
  label: string;
  /** What a careless click would cost, in one clause. */
  cost: string;
}

export const GUARD_PATHS: readonly GuardPath[] = [
  {
    id: "delete-row",
    module: "components/DataTable.tsx",
    decides: "dangerPrompt",
    silent: "没有待删除的行时，删除按钮不该出现",
    label: "删除整行",
    cost: "那一行的所有单元格，删掉后可以用「撤销删除」找回",
  },
  {
    id: "clear-rules",
    module: "components/RuleManagerDialog.tsx",
    decides: "dangerPrompt",
    silent: "规则为 0 条时「全部清除」是禁用的",
    label: "清空条件格式规则",
    cost: "全部着色规则，数据本身不动",
  },
  {
    id: "close-tab",
    module: "lib/closeguard.ts",
    decides: "closeGuard",
    silent: "没有未提交的预览时，关标签不问",
    label: "关掉标签",
    cost: "还没提交的预览改动，已经写进文件的改动不受影响",
  },
];

/** Guards that must exist exactly once: a second path for the same action is the bug. */
export function duplicateGuards(ids: readonly string[]): string[] {
  const seen = new Set<string>();
  const twice: string[] = [];
  for (const id of ids) {
    if (seen.has(id) && !twice.includes(id)) twice.push(id);
    seen.add(id);
  }
  return twice;
}
