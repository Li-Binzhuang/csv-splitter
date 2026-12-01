// Keep the current sort visible when a search has no matches.

import type { FavOrder } from "./favsort.ts";

export function emptySortNote(order: FavOrder | null): string {
  if (order === null) return "";
  return order === "az" ? "排序保持不变：按名称 A→Z。" : "排序保持不变：按名称 Z→A。";
}

export function emptySortNoteCount(order: FavOrder | null): number {
  return order === null ? 0 : 1;
}

/** Note shown when a no-match search keeps the clause-count order. */
export function emptyClauseSortNote(byClauses: boolean): string {
  return byClauses ? "排序保持不变：按条件数降序。" : "";
}

export function emptyClauseSortCount(byClauses: boolean): number {
  return byClauses ? 1 : 0;
}

/** One combined sort note so name and clause-count messages never double up. */
export function emptySortSummary(order: FavOrder | null, byClauses: boolean): string {
  if (byClauses) return emptyClauseSortNote(true);
  return emptySortNote(order);
}

export function emptySortSummaryCount(order: FavOrder | null, byClauses: boolean): number {
  return emptySortSummary(order, byClauses) === "" ? 0 : 1;
}
