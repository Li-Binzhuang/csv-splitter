// Badge showing whether a saved set ANDs or ORs its clauses.

import type { FilterFavourite } from "./filterfav.ts";

export function favModeBadge(fav: FilterFavourite): string {
  return fav.mode === "any" ? "任一条件" : "全部条件";
}

export function favModeBadges(favs: readonly FilterFavourite[]): string[] {
  return favs.map(favModeBadge);
}
