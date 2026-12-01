// Sort saved filter sets by display name.

import type { FilterFavourite } from "./filterfav.ts";

export type FavOrder = "az" | "za";

export function sortFavs(favs: readonly FilterFavourite[], order: FavOrder): FilterFavourite[] {
  const copy = [...favs];
  copy.sort((a, b) => (order === "az" ? a.name.localeCompare(b.name) : b.name.localeCompare(a.name)));
  return copy;
}

export function sortButtonLabel(order: FavOrder): string {
  return order === "az" ? "按名称 A→Z" : "按名称 Z→A";
}

export function sortSummary(order: FavOrder): string {
  return order === "az" ? "当前按名称升序" : "当前按名称降序";
}

/** Most-filtered sets first, ties broken by name. */
export function sortFavsByClauses(favs: readonly FilterFavourite[]): FilterFavourite[] {
  return [...favs].sort((a, b) => b.clauses.length - a.clauses.length || a.name.localeCompare(b.name));
}

export function clauseSortLabel(): string {
  return "按条件数排序";
}

export function clauseSortSummary(): string {
  return "当前按条件数降序";
}
