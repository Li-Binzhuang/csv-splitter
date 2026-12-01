// Chart legend items: one entry per backend series. The legend can be hidden
// without changing the plotted data.

export interface LegendItem {
  name: string;
  color: string;
}

export function legendItems(series: readonly { name: string }[], colors: readonly string[]): LegendItem[] {
  return series.map((entry, index) => ({
    name: entry.name || `系列 ${index + 1}`,
    color: colors[index % Math.max(1, colors.length)] ?? "#2f6fed",
  }));
}

export function legendCount(series: readonly { name: string }[]): number {
  return series.length;
}

export function legendSummary(series: readonly { name: string }[]): string {
  return `${legendCount(series)} 个序列`;
}
