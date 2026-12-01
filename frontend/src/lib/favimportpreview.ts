// Preview imported filter sets before merging: names and count from the file.

import type { FilterFavourite } from "./filterfav.ts";

export function importPreviewNames(favs: readonly FilterFavourite[]): string[] {
  return favs.map((fav) => fav.name);
}

export function importPreviewCount(favs: readonly FilterFavourite[]): number {
  return favs.length;
}

export function importPreviewSummary(favs: readonly FilterFavourite[]): string {
  return favs.length === 0 ? "文件中没有可用收藏" : `将导入 ${favs.length} 条收藏`;
}
