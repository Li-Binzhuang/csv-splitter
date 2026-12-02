// The activity list says what happened but could not do anything with it. A filter entry
// that carries the query it used can be clicked to bring that view back — as long as the
// entry is about the sheet currently open.

import type { ActivityEntry } from "./activitylog.ts";

export interface ReplayPayload {
  where: string;
  order: string;
}

/** Entries that can restore a view, and entries that are only a record. */
export function canReplay(entry: ActivityEntry | undefined, currentPath: string): { ok: boolean; why: string } {
  if (!entry) return { ok: false, why: "还没有可重现的操作" };
  if (!entry.replay) return { ok: false, why: "这条记录只记事，不能重现" };
  if (entry.withdrawnAt) return { ok: false, why: "这条改动已经撤回了" };
  if (entry.path && currentPath && entry.path !== currentPath) {
    return { ok: false, why: `这条记录属于另一张表（${entry.path}）` };
  }
  return { ok: true, why: "" };
}

/** What the button promises. Empty when there is nothing to click. */
export function replayLabel(entry: ActivityEntry | undefined): string {
  if (!entry?.replay) return "";
  return entry.replay.where ? "恢复这次筛选" : "回到这次视图";
}

/** One line describing what would come back, for a tooltip. */
export function replayDetail(entry: ActivityEntry | undefined): string {
  if (!entry?.replay) return "";
  const where = entry.replay.where ? `筛选 ${entry.replay.where}` : "不筛选";
  const order = entry.replay.order ? `排序 ${entry.replay.order}` : "不排序";
  return `${where}，${order}`;
}

export function sameView(a: ReplayPayload, b: ReplayPayload): boolean {
  return a.where === b.where && a.order === b.order;
}
