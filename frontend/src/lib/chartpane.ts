// The chart strip is `flex: none` and always takes its natural height, so opening two
// charts squeezes the table into a few rows. It needs a size the user controls, and a way
// to get the table back without closing the charts.

export const CHART_MIN = 120;
export const CHART_MAX = 620;
export const CHART_DEFAULT = 240;

const KEY = "csvx.chartpane.v1";

export interface ChartPaneState {
  /** Charts stay inserted; collapsed just hides the canvas. */
  collapsed: boolean;
  height: number;
}

export function clampChartHeight(height: number): number {
  if (!Number.isFinite(height)) return CHART_DEFAULT;
  return Math.min(CHART_MAX, Math.max(CHART_MIN, Math.round(height)));
}

/** Dragging the bottom edge down makes the strip taller. */
export function resizeChartFromDrag(startHeight: number, deltaY: number): number {
  return clampChartHeight(startHeight + deltaY);
}

export function toggleChartPane(state: ChartPaneState): ChartPaneState {
  return { ...state, collapsed: !state.collapsed };
}

export function loadChartPane(): ChartPaneState {
  const fallback: ChartPaneState = { collapsed: false, height: CHART_DEFAULT };
  try {
    const raw = globalThis.localStorage?.getItem(KEY);
    if (!raw) return fallback;
    const parsed = JSON.parse(raw) as Partial<ChartPaneState>;
    return {
      collapsed: parsed.collapsed === true,
      height: clampChartHeight(Number(parsed.height ?? CHART_DEFAULT)),
    };
  } catch {
    return fallback;
  }
}

export function saveChartPane(state: ChartPaneState): void {
  try {
    globalThis.localStorage?.setItem(
      KEY,
      JSON.stringify({ collapsed: state.collapsed, height: clampChartHeight(state.height) }),
    );
  } catch {
    // The size still applies this session.
  }
}

/** The words on the toggle say what the click will do, not what the state is. */
export function chartPaneLabel(collapsed: boolean): string {
  return collapsed ? "展开图表" : "收起图表";
}
