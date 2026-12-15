// First-run guidance: a sheet is open and nothing has been done to it yet.
//
// Opening a 5,000,000-row file drops a person in front of a grid and a menu bar. Nothing
// says what this thing is good for, so the safest move is to close it. Three buttons that
// really work beat a tour: look at a column's values, summarise a column, take a small
// export and check it.

export interface FirstRunState {
  hasSheet: boolean;
  hasFilter: boolean;
  hasOrder: boolean;
  editCount: number;
  dismissed: boolean;
}

export interface FirstRunStep {
  /** A command id the shell already knows how to run. */
  id: "filter" | "panel:stats" | "export-sample" | "folder-health";
  label: string;
  why: string;
}

export const FIRST_RUN_STEPS: readonly FirstRunStep[] = [
  {
    // 目录级体检是「表多才用得上」的能力：只开一张表的人**永远撞不到它**，除非有人在这里说一句。
    id: "folder-health",
    label: "看看这个文件夹里哪几张表要先处理",
    why: "一次看完目录里所有表、按脏的程度排序，点一行进入那张表",
  },
  {
    id: "filter",
    label: "看看某一列有哪些取值",
    why: "筛选中直接列出该列最常见的值，各有多少行",
  },
  {
    id: "panel:stats",
    label: "统计某一列",
    why: "数值列求和/均值，文本列看分布，结果由后端算",
  },
  {
    id: "export-sample",
    label: "先导一小段看看",
    why: "导出前 1,000 行，确认格式和编码没问题再导全表",
  },
];

const KEY = "csvx.firstrun.dismissed";

export function loadFirstRunDismissed(): boolean {
  try {
    return globalThis.localStorage?.getItem(KEY) === "1";
  } catch {
    return false;
  }
}

export function dismissFirstRun(): void {
  try {
    globalThis.localStorage?.setItem(KEY, "1");
  } catch {
    // The strip comes back next time; nothing else changes.
  }
}

/** Show the strip only while the user has not yet done anything to the sheet. */
export function showFirstRun(state: FirstRunState): boolean {
  if (!state.hasSheet || state.dismissed) return false;
  if (state.hasFilter || state.hasOrder || state.editCount > 0) return false;
  return true;
}
