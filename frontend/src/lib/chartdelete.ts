// A chart card's 删除 button sat right next to 编辑, one slip away from losing a chart that
// took three dropdowns to build. Deleting asks first, and the notice afterwards can undo it.

export interface ChartLike {
  id: string;
  kind?: string;
  x?: string;
  y?: string;
  agg?: string;
}

/**
 * Says which chart, in the words the card already shows, so the question is unambiguous.
 * The kind arrives as a raw token ("bar"); the card shows 柱状图, and so must the question.
 */
export function deleteConfirmText(chart: ChartLike, kindLabel = (kind: string) => kind): string {
  const kind = chart.kind ? kindLabel(chart.kind) : "图表";
  const shape = chart.x && chart.y ? `（${chart.x} → ${chart.y}${chart.agg ? `:${chart.agg}` : ""}）` : "";
  return `删除这个${kind}${shape}？删掉后可以用「撤销」找回来。`;
}

export interface RemovedChart<T> {
  chart: T;
  index: number;
}

/** Removes by id and remembers where it was, so undo puts it back in place, not at the end. */
export function removeChartAt<T extends ChartLike>(charts: readonly T[], id: string): {
  charts: T[];
  removed: RemovedChart<T> | null;
} {
  const index = charts.findIndex((chart) => chart.id === id);
  if (index < 0) return { charts: [...charts], removed: null };
  return {
    charts: charts.filter((chart) => chart.id !== id),
    removed: { chart: charts[index], index },
  };
}

/** Undo: back to the same position; a second undo of the same chart is a no-op. */
export function restoreChart<T extends ChartLike>(charts: readonly T[], removed: RemovedChart<T> | null): T[] {
  if (!removed) return [...charts];
  if (charts.some((chart) => chart.id === removed.chart.id)) return [...charts];
  const next = [...charts];
  next.splice(Math.min(Math.max(0, removed.index), next.length), 0, removed.chart);
  return next;
}

export function undoneDeleteText(removed: RemovedChart<ChartLike> | null): string {
  return removed ? "图表已删除——点「撤销」可以放回原位" : "";
}
