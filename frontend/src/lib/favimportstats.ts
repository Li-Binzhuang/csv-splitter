// Pre-merge stats: how many entries will be added versus skipped as duplicates.

import type { FilterFavourite } from "./filterfav.ts";

export interface ImportStats {
  added: number;
  skipped: number;
}

export function importStats(
  incoming: readonly FilterFavourite[],
  existing: readonly string[],
): ImportStats {
  let added = 0;
  for (const fav of incoming) {
    if (!existing.includes(fav.name)) added += 1;
  }
  return { added, skipped: incoming.length - added };
}

export function importStatsLabel(stats: ImportStats): string {
  return `将新增 ${stats.added} 条，跳过 ${stats.skipped} 条`;
}
