// Numeric range filtering: two sliders set a lower and an upper bound for one
// numeric column; the app turns them into `col>=lo` / `col<=hi` clauses, and the
// same numbers are what the filter contains — nothing is typed as syntax.

export interface RangeBounds {
  /** Smallest value in the column. */
  lo: number;
  /** Largest value in the column. */
  hi: number;
}

export interface RangePick {
  lo: number;
  hi: number;
}

/** `SELECT MIN(x) AS lo, MAX(x) AS hi FROM t` → numbers; empty/invalid → null. */
export function parseBounds(rows: readonly (readonly string[])[]): RangeBounds | null {
  const row = rows[0];
  if (!row || row.length < 2) return null;
  const rawLo = String(row[0] ?? "").trim();
  const rawHi = String(row[1] ?? "").trim();
  if (rawLo === "" || rawHi === "") return null;
  const lo = Number(rawLo);
  const hi = Number(rawHi);
  if (!Number.isFinite(lo) || !Number.isFinite(hi)) return null;
  if (hi < lo) return null;
  return { lo, hi };
}

function decimals(value: number): number {
  const text = String(value);
  if (text.includes("e") || text.includes("E")) return 6;
  const dot = text.indexOf(".");
  return dot < 0 ? 0 : text.length - dot - 1;
}

/** Step that lets a slider reach both ends without absurd precision. */
export function sliderStep(bounds: RangeBounds): number {
  const span = Math.abs(bounds.hi - bounds.lo);
  const places = Math.min(6, Math.max(decimals(bounds.lo), decimals(bounds.hi)));
  if (span === 0) return Math.pow(10, -places);
  const raw = span / 100;
  const magnitude = Math.pow(10, Math.floor(Math.log10(raw)));
  return Math.max(Math.pow(10, -places), magnitude);
}

export function clampRange(pick: RangePick, bounds: RangeBounds): RangePick {
  const lo = Math.max(bounds.lo, Math.min(pick.lo, bounds.hi));
  const hi = Math.max(bounds.lo, Math.min(pick.hi, bounds.hi));
  return lo <= hi ? { lo, hi } : { lo: hi, hi: lo };
}

/** Compact number for a clause: no separators, no trailing zeros. */
export function formatBound(value: number): string {
  if (!Number.isFinite(value)) return "0";
  return String(Number(value.toFixed(6)));
}

/**
 * The clauses for a pick. A bound at the column's own edge adds nothing, and a
 * full-range pick filters nothing at all.
 */
export function buildRangeFilter(column: string, pick: RangePick, bounds: RangeBounds): string[] {
  const name = column.trim();
  if (!name) return [];
  const { lo, hi } = clampRange(pick, bounds);
  const clauses: string[] = [];
  if (lo > bounds.lo) clauses.push(`${name}>=${formatBound(lo)}`);
  if (hi < bounds.hi) clauses.push(`${name}<=${formatBound(hi)}`);
  return clauses;
}

/** "amount 介于 100 与 900 之间" / "amount 不小于 100". */
export function describeRange(column: string, pick: RangePick, bounds: RangeBounds): string {
  const { lo, hi } = clampRange(pick, bounds);
  const low = formatBound(lo);
  const high = formatBound(hi);
  if (lo <= bounds.lo && hi >= bounds.hi) return `${column} 不限范围`;
  if (lo <= bounds.lo) return `${column} 不大于 ${high}`;
  if (hi >= bounds.hi) return `${column} 不小于 ${low}`;
  return `${column} 介于 ${low} 与 ${high} 之间`;
}

/** "范围 103 – 89,998" — the dialog's header line. */
export function boundsLabel(bounds: RangeBounds): string {
  return `范围 ${bounds.lo.toLocaleString()} – ${bounds.hi.toLocaleString()}`;
}

/** Clamp and round a raw slider/input value for display in the two boxes. */
export function tidyBound(value: number, bounds: RangeBounds): number {
  return clampRange({ lo: value, hi: value }, bounds).lo;
}

/** SQL that asks the backend for the column's min and max (identifier quoted). */
export function boundsSql(column: string): string {
  const quoted = `"${column.replace(/"/g, '""')}"`;
  return `SELECT MIN(${quoted}) AS lo, MAX(${quoted}) AS hi FROM t`;
}
