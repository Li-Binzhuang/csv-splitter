// Feedback after exporting saved filter sets: count must match the list.

export function favExportNotice(count: number, filename: string): string {
  return count === 0
    ? "没有可导出的收藏"
    : `已导出 ${count} 条收藏到 ${filename}`;
}

export function favExportCount(favs: readonly unknown[]): number {
  return favs.length;
}
