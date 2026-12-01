// Stored column widths are "locked" widths: they survive reloads and override
// autofit. The header badge makes that visible without blocking the drag.

import type { WidthStore } from "./resize.ts";

export interface LockedWidth {
  column: string;
  width: number;
}

export function lockedWidths(store: WidthStore, path: string): LockedWidth[] {
  const forPath = store[path] ?? {};
  return Object.entries(forPath)
    .filter(([, width]) => typeof width === "number")
    .map(([column, width]) => ({ column, width }))
    .sort((a, b) => a.column.localeCompare(b.column));
}

export function lockedCount(store: WidthStore, path: string): number {
  return lockedWidths(store, path).length;
}

export function lockBadgeTitle(column: string): string {
  return `${column} 列宽已锁定（双击列边恢复自适应）`;
}
