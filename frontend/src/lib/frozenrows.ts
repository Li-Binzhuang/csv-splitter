// Frozen rows: the first N data rows stay on screen while the rest scrolls.
// The grid renders them in their own body and starts the scrolling window after
// them, so a row is never drawn twice.

export const FROZEN_ROW_OPTIONS = [0, 1, 2, 3, 5] as const;
export const MAX_FROZEN_ROWS = 5;

export function clampFrozenRows(count: number, totalRows: number): number {
  if (!Number.isFinite(count) || count <= 0) return 0;
  return Math.max(0, Math.min(MAX_FROZEN_ROWS, Math.floor(count), totalRows));
}

export interface RowSplit {
  /** 0..frozen — always rendered in the sticky body. */
  frozenTo: number;
  /** Start of the scrolling window; skips the frozen rows. */
  scrollFrom: number;
  scrollTo: number;
}

export function rowSplit(from: number, to: number, frozen: number): RowSplit {
  const frozenTo = Math.max(0, Math.min(frozen, to));
  const scrollFrom = Math.max(from, frozenTo);
  return { frozenTo, scrollFrom, scrollTo: Math.max(scrollFrom, to) };
}

/** Stacking offset for a frozen row: below the sticky header, by row height. */
export function frozenTop(headerHeight: number, index: number, rowHeight: number): number {
  return headerHeight + index * rowHeight;
}

export function frozenLabel(count: number): string {
  return count === 0 ? "none" : `${count} row(s)`;
}
