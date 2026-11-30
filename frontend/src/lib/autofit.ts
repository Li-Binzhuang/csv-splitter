// Autofit keeps a column as wide as the text the user is actually looking at.
// Widths only grow during a scroll pass (never shrink), so the grid does not jitter.
// A one-shot batch path also re-measures every visible column on demand.

import { MAX_COLUMN_WIDTH, MIN_COLUMN_WIDTH, estimateWidth } from "./widths.ts";

export interface WidthMemory {
  [column: string]: number;
}

export const AUTOFIT_MIN = 48;
export const AUTOFIT_MAX = 320;
export const AUTOFIT_SAMPLE = 200;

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

/** Widths in column order, falling back to a hard minimum for never-seen columns. */
export function widthsFor(columns: string[], memory: WidthMemory): number[] {
  return columns.map((column) => memory[column] ?? MIN_COLUMN_WIDTH);
}

/** True when something actually widened — callers use it to skip a re-render. */
export function grew(before: WidthMemory, after: WidthMemory): boolean {
  return Object.keys(after).some((column) => (after[column] ?? 0) > (before[column] ?? 0));
}

/** Display width: CJK/full-width characters count double. */
export function displayWidth(text: string): number {
  let width = 0;
  for (const char of text) {
    width += /[\u3000-\u9fff\uff00-\uffef]/.test(char) ? 2 : 1;
  }
  return width;
}

export function autofitWidth(
  header: string,
  values: readonly string[],
  min = AUTOFIT_MIN,
  max = AUTOFIT_MAX,
): number {
  const widest = Math.max(displayWidth(header), ...values.map(displayWidth));
  return Math.max(min, Math.min(max, Math.round(widest * 7 + 20)));
}

/** One width per column from a sampled window — the exact number of inputs. */
export function autofitWidths(
  columns: readonly string[],
  rows: readonly (readonly string[])[],
): Record<string, number> {
  const widths: Record<string, number> = {};
  columns.forEach((column, index) => {
    widths[column] = autofitWidth(column, rows.map((row) => row[index] ?? ""));
  });
  return widths;
}

export function autofitSummary(count: number): string {
  return `已自适应 ${count} 列`;
}

export { estimateWidth };
