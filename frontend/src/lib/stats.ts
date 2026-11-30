// Presentation helpers for `/stats` (profile). The backend samples and computes
// every number; this file only rounds and formats what it returns.

export interface NumericSummary {
  count: number;
  min: number;
  max: number;
  sum: number;
  mean: number;
  median: number;
}

export interface ColumnProfile {
  name: string;
  rows: number;
  ragged: number;
  empty: number;
  nonEmpty: number;
  distinct: number;
  distinctTruncated?: boolean;
  numeric: NumericSummary | null;
  mixedTypes?: boolean;
  top: [string, number][];
}

export function emptyShare(column: ColumnProfile): number {
  if (column.rows <= 0) return 0;
  return column.empty / column.rows;
}

/** One decimal percentage for the card; never NaN. */
export function formatShare(share: number): string {
  if (!Number.isFinite(share) || share < 0) return "0.0%";
  return `${(share * 100).toFixed(1)}%`;
}

/** Compact numbers so a 120k mean does not stretch the card. */
export function formatNumber(value: number | null | undefined): string {
  if (value === null || value === undefined || !Number.isFinite(value)) return "—";
  const rounded = Math.abs(value) >= 1000 ? value.toFixed(0) : value.toFixed(3);
  return rounded.endsWith(".000") ? rounded.slice(0, -4) : rounded;
}

export function topValues(column: ColumnProfile, limit = 3): [string, number][] {
  return column.top.slice(0, limit);
}
