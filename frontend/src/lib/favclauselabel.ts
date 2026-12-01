// Show the clause count for each saved filter set.

import type { FilterFavourite } from "./filterfav.ts";

export function clauseCountLabel(fav: FilterFavourite): string {
  return `${fav.clauses.length} 条条件`;
}

export function clauseCountLabels(favs: readonly FilterFavourite[]): string[] {
  return favs.map(clauseCountLabel);
}
