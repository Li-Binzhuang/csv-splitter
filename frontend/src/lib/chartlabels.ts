// Bar value labels. One label per non-zero bar; zero bars stay unlabeled so the
// plot does not clutter. Values come from /chart, never recomputed here.

export function labelCount(points: readonly (number | null | undefined)[]): number {
  return points.filter((point) => typeof point === "number" && point !== 0).length;
}

export function formatLabel(value: number): string {
  const abs = Math.abs(value);
  if (abs >= 1_000_000) return `${(value / 1_000_000).toFixed(1)}M`;
  if (abs >= 10_000) return `${(value / 1_000).toFixed(1)}k`;
  if (abs >= 1000) return `${(value / 1_000).toFixed(2)}k`;
  return Number.isInteger(value) ? String(value) : value.toFixed(2);
}
