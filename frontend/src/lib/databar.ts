// Data bars: a tiny bar behind the cell text, scaled to the column's sampled max.
// Display only — the value is never rounded and nothing is written.

export interface BarScale {
  column: string;
  max: number;
  min: number;
}

/** Numeric max/min over the sampled rows of one column; null when none parse. */
export function scaleFor(column: string, values: (string | undefined)[]): BarScale | null {
  let max = Number.NEGATIVE_INFINITY;
  let min = Number.POSITIVE_INFINITY;
  let seen = false;
  for (const raw of values) {
    if (typeof raw !== "string") continue;
    const text = raw.trim().replace(/,/g, "");
    if (text === "") continue;
    const value = Number(text);
    if (!Number.isFinite(value)) continue;
    if (value > max) max = value;
    if (value < min) min = value;
    seen = true;
  }
  return seen ? { column, max, min } : null;
}

/** Percent 0–100 of the bar for one cell; non-numbers produce no bar. */
export function barPercent(cell: string, scale: BarScale | undefined): number | null {
  if (!scale) return null;
  const text = cell.trim().replace(/,/g, "");
  if (text === "") return null;
  const value = Number(text);
  if (!Number.isFinite(value)) return null;
  const span = scale.max - scale.min;
  if (span <= 0) return 100;
  const fraction = (value - scale.min) / span;
  return Math.max(0, Math.min(100, Math.round(fraction * 100)));
}

/** Bars are built once per column from the sampled rows, in column order. */
export function scalesFrom(
  columns: string[],
  rows: (string | undefined)[][],
): BarScale[] {
  return columns
    .map((column, index) => scaleFor(column, rows.map((row) => row[index])))
    .filter((scale): scale is BarScale => scale !== null);
}
