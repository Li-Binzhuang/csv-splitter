// Autofit keeps a column as wide as the text the user is actually looking at. Widths
// only ever grow during a scroll pass (never shrink), so the grid does not jitter.

import { estimateWidth, MAX_COLUMN_WIDTH, MIN_COLUMN_WIDTH } from "./widths.ts";

export interface WidthMemory {
  [column: string]: number;
}

/** Widest cell in this window per column, clamped like the initial estimate. */
export function windowWidths(
  columns: string[],
  rows: (string | undefined)[][],
  base: number[],
): number[] {
  return columns.map((_column, index) => {
    let widest = base[index] ?? MIN_COLUMN_WIDTH;
    for (const row of rows) {
      const value = row[index];
      if (typeof value !== "string" || value.length === 0) continue;
      const pixels = Math.round(value.length * 7.2 + 24);
      const clamped = Math.max(MIN_COLUMN_WIDTH, Math.min(MAX_COLUMN_WIDTH, pixels));
      if (clamped > widest) widest = clamped;
    }
    return widest;
  });
}

/** Merge a measured window into the remembered widths; growth only. */
export function widen(memory: WidthMemory, columns: string[], measured: number[]): WidthMemory {
  const next: WidthMemory = { ...memory };
  columns.forEach((column, index) => {
    const width = measured[index] ?? MIN_COLUMN_WIDTH;
    if (width > (next[column] ?? MIN_COLUMN_WIDTH)) next[column] = width;
  });
  return next;
}

/** Widths in column order, falling back to an estimate for never-seen columns. */
export function widthsFor(columns: string[], memory: WidthMemory): number[] {
  return columns.map((column) => memory[column] ?? MIN_COLUMN_WIDTH);
}

/** True when something actually widened — callers use it to skip a re-render. */
export function grew(before: WidthMemory, after: WidthMemory): boolean {
  return Object.keys(after).some((column) => (after[column] ?? 0) > (before[column] ?? 0));
}

export { estimateWidth };
