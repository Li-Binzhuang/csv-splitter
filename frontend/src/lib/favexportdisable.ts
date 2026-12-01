// Disable the favourites export when the list is empty.

export function canExportFavs(count: number): boolean {
  return count > 0;
}

export function disabledExportCount(count: number): number {
  return canExportFavs(count) ? 0 : 1;
}

export function exportDisabledTitle(count: number): string {
  return canExportFavs(count) ? "导出收藏为 JSON" : "没有可导出的收藏";
}

/** Hover title: state exact count and target filename when export is enabled. */
export function exportTitle(count: number, filename: string): string {
  return count === 0
    ? "没有可导出的收藏"
    : `导出 ${count} 条收藏到 ${filename}`;
}
