// Width-reset feedback: report how many stored widths returned to autofit.

import type { WidthStore } from "./resize.ts";

export function resetWidthCount(store: WidthStore, path: string): number {
  return Object.keys(store[path] ?? {}).length;
}

export function widthResetNotice(count: number): string {
  return count === 0 ? "列宽已是自适应" : `${count} 列宽度已回到自适应`;
}

export function widthResetSummary(): string {
  return "清除本表所有手动列宽";
}
