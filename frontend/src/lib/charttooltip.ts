// Native SVG tooltips for chart points: category plus the backend value. The
// browser shows them on hover; no data is computed here.

export function tooltipText(category: string, value: number | null | undefined): string {
  const label = category.trim() === "" ? "（空）" : category;
  return `${label} · ${Number(value ?? 0).toLocaleString("en-US")}`;
}

export function tooltipCount(points: readonly unknown[]): number {
  return points.length;
}

export function drillHint(shift: boolean): string {
  return shift ? "点击将下钻筛选" : "点击将高亮";
}
