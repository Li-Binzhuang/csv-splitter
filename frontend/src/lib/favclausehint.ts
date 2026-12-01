// Hover summary of a saved set's clauses: first few clauses plus a +N marker.

import type { FilterFavourite } from "./filterfav.ts";

export function clausePreview(fav: FilterFavourite, max = 3, sep = " · "): string {
  const shown = fav.clauses.slice(0, max);
  const rest = fav.clauses.length - shown.length;
  return rest > 0 ? `${shown.join(sep)}${sep}+${rest}` : shown.join(sep);
}

export function clausePreviewCount(favs: readonly FilterFavourite[]): number {
  return favs.length;
}
