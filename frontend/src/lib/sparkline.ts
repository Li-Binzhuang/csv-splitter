// In-row sparkline over the visible numeric columns. The grid already holds the
// cells; this only normalises them for an SVG polyline.

export interface SparkColumn {
  name: string;
  kind: string;
}

export function numericSeries(
  row: readonly string[],
  columns: readonly string[],
  visible: readonly string[],
  kinds: ReadonlyMap<string, string>,
): number[] {
  const out: number[] = [];
  for (const name of visible) {
    const kind = (kinds.get(name) ?? "").toLowerCase();
    if (kind !== "number" && kind !== "int") continue;
    const index = columns.indexOf(name);
    const value = Number(row[index] ?? "");
    if (Number.isFinite(value)) out.push(value);
  }
  return out;
}

export function sparklinePoints(values: readonly number[], width = 40, height = 12): string {
  if (values.length === 0) return "";
  if (values.length === 1) return `0,${height / 2}`;
  const min = Math.min(...values);
  const max = Math.max(...values);
  const span = max - min || 1;
  return values
    .map((value, index) => {
      const x = (index / (values.length - 1)) * width;
      const y = height - ((value - min) / span) * height;
      return `${x.toFixed(1)},${y.toFixed(1)}`;
    })
    .join(" ");
}

export function sparklineLabel(values: readonly number[]): string {
  if (values.length < 2) return "趋势：数值不足";
  const rising = values[values.length - 1] >= values[0];
  return `趋势：${values.length} 列 · ${rising ? "上行" : "下行"}`;
}
