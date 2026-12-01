// Applying a saved filter set: echo its name, clause count and the matched rows
// the backend reported.

import type { FilterFavourite } from "./filterfav.ts";

export function favApplyNotice(fav: FilterFavourite, matched: number | null): string {
  const base = `已套用筛选「${fav.name}」：${fav.clauses.length} 条 · ${fav.mode === "any" ? "任一" : "全部"}`;
  return matched === null ? base : `${base} · matched ${matched}`;
}

export function favApplyCount(applications: readonly string[]): number {
  return applications.length;
}
