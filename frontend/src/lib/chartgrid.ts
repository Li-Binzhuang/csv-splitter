// Chart gridline preference. One boolean per browser, persisted; the SVG just
// draws light ticks when it is on.

export const CHART_GRID_KEY = "csvx.chartgrid.v1";

export function parseGrid(raw: string | null): boolean {
  if (raw === "off" || raw === "false" || raw === "0") return false;
  return true;
}

export function serializeGrid(on: boolean): string {
  return on ? "on" : "off";
}

export function gridTicks(length: number, count: number): number[] {
  if (!Number.isFinite(length) || length <= 0 || count <= 0) return [];
  return Array.from({ length: count }, (_, index) => ((index + 1) / (count + 1)) * length);
}

export function gridLabel(on: boolean): string {
  return on ? "隐藏网格线" : "显示网格线";
}
