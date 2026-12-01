// Chart click history. Each pick is remembered with the chart title, its x
// column and value; undo pops the last pick so the panel can return to it.

export interface ChartClick {
  chart: string;
  column: string;
  value: string;
  drill: boolean;
}

export const CHART_HISTORY_LIMIT = 20;

export function pushClick(
  history: readonly ChartClick[],
  click: ChartClick,
  limit = CHART_HISTORY_LIMIT,
): ChartClick[] {
  return [...history, click].slice(-limit);
}

export function undoClick(history: readonly ChartClick[]): ChartClick[] {
  return history.slice(0, -1);
}

export function clickLabel(click: ChartClick): string {
  return `${click.chart || click.column} · ${click.value}${click.drill ? "（下钻）" : ""}`;
}

export function historySummary(history: readonly ChartClick[]): string {
  return `点击历史 ${history.length}`;
}

/** Clear the click history; the panel becomes empty. */
export function clearClicks(_history: readonly ChartClick[]): ChartClick[] {
  return [];
}

export function clearClickNotice(count: number): string {
  return count === 0 ? "点击历史已为空" : `已清除 ${count} 条点击历史`;
}

/** Feedback after undo: name the click that was popped. */
export function undoClickNotice(click: ChartClick | null): string {
  return click ? `已撤销：${clickLabel(click)}` : "没有可撤销的点击";
}
