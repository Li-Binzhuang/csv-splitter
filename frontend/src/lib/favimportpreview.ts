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

/** Names in the file that already exist locally; they will be skipped. */
export function importConflictNames(
  incoming: readonly FilterFavourite[],
  existing: readonly string[],
): string[] {
  return incoming.filter((fav) => existing.includes(fav.name)).map((fav) => fav.name);
}

export function importConflictSummary(conflicts: readonly string[]): string {
  return conflicts.length === 0 ? "无重名冲突" : `${conflicts.length} 条重名将跳过`;
}
