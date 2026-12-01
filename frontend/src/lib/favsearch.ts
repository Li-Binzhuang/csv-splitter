// Filter the favourites list by a case-insensitive name query.

import type { FilterFavourite } from "./filterfav.ts";

export function searchFavs(favs: readonly FilterFavourite[], query: string): FilterFavourite[] {
  const q = query.trim().toLowerCase();
  if (q === "") return [...favs];
  return favs.filter((fav) => fav.name.toLowerCase().includes(q));
}

export function searchSummary(shown: number, total: number, query: string): string {
  return query.trim() === ""
    ? `${total} 条收藏`
    : `匹配 ${shown} / ${total} 条`;
}
