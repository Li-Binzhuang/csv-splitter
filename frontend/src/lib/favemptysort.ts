// Keep the current sort visible when a search has no matches.

import type { FavOrder } from "./favsort.ts";

export function emptySortNote(order: FavOrder | null): string {
  if (order === null) return "";
  return order === "az" ? "排序保持不变：按名称 A→Z。" : "排序保持不变：按名称 Z→A。";
}

export function emptySortNoteCount(order: FavOrder | null): number {
  return order === null ? 0 : 1;
}
