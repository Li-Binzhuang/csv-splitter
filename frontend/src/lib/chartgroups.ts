// Legend groups: each backend series gets a numbered group so the mapping from
// legend to plotted line stays obvious. One group per series.

export interface LegendGroup {
  index: number;
  label: string;
  color: string;
}

export function legendGroups(
  series: readonly { name: string }[],
  colors: readonly string[],
  valueLabel = "",
): LegendGroup[] {
  return series.map((entry, index) => ({
    index: index + 1,
    label: `${entry.name || `系列 ${index + 1}`}${valueLabel ? ` · ${valueLabel}` : ""}`,
    color: colors[index % Math.max(1, colors.length)] ?? "#2f6fed",
  }));
}

export function groupCount(series: readonly unknown[]): number {
  return series.length;
}

export function groupSummary(series: readonly unknown[]): string {
  return `${series.length} 组图例`;
}
