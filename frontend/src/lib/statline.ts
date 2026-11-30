// One-line sampled aggregate for the active column. The numbers come from
// `/stats` (a 5,000-row sample), never from the browser.

export interface SampleAggregate {
  count: number;
  sum: number;
  mean: number;
}

export interface StatLine {
  column: string;
  sampled: number;
  aggregate: SampleAggregate;
}

/** Compact money-ish number: 1,258,519,2861 is unreadable in a status bar. */
export function compact(value: number): string {
  if (!Number.isFinite(value)) return "—";
  const abs = Math.abs(value);
  if (abs >= 1_000_000_000) return `${(value / 1_000_000_000).toFixed(2)}B`;
  if (abs >= 1_000_000) return `${(value / 1_000_000).toFixed(2)}M`;
  if (abs >= 1_000) return `${(value / 1_000).toFixed(1)}K`;
  return abs >= 10 ? value.toFixed(0) : value.toFixed(2);
}

/** "amount · 采样 5,000 行 · sum 1.26M · mean 251,703.86" */
export function statLine(line: StatLine): string {
  const { column, sampled, aggregate } = line;
  return `${column} · 采样 ${sampled.toLocaleString()} 行 · sum ${compact(aggregate.sum)} · mean ${compact(aggregate.mean)}`;
}

/** The line for a column, or null when the sample had no numeric values. */
export function lineFor(
  columns: { name: string; sampled: number; numeric?: SampleAggregate | null }[],
  column: string | undefined,
): StatLine | null {
  if (!column) return null;
  const found = columns.find((entry) => entry.name === column);
  if (!found?.numeric || found.numeric.count <= 0) return null;
  return { column: found.name, sampled: found.sampled, aggregate: found.numeric };
}
