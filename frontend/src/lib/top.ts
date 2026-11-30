// Top-value chips: `/analyze` already counted them per column; this only sorts
// defensively and caps what the panel renders.

export const MAX_TOP_VALUES = 12;

export interface TopValue {
  value: string;
  count: number;
}

export function topValues(top: [string, number][], limit = MAX_TOP_VALUES): TopValue[] {
  const values: TopValue[] = [];
  for (const [value, count] of top) {
    if (typeof value !== "string") continue;
    values.push({ value, count: Number.isFinite(count) ? count : 0 });
    if (values.length >= limit) break;
  }
  return values;
}

/** Share of the sampled rows, so a panel can say "12 of 20 (60%)". */
export function countShare(count: number, sampled: number): string {
  if (!Number.isFinite(sampled) || sampled <= 0) return "";
  return `${((count / sampled) * 100).toFixed(0)}%`;
}
