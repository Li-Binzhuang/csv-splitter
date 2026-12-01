// Double-clicking a column edge fits exactly that column to sampled content and
// leaves a one-line notice. One hint per operated column.

export function columnFitHint(column: string, width: number): string {
  return `${column} 已自适应 · ${Math.round(width)}px`;
}

export function columnFitCount(columns: readonly string[]): number {
  return columns.length;
}

export function fitSample(count: number): number {
  return Math.max(1, Math.min(200, count));
}
