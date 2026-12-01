// Chart specs are UI objects: the backend computes the points (`/chart`), this
// module keeps the user's choices (region, kind, titles) and stores them per sheet.

export type ChartKind = "bar" | "line" | "pie";

export interface ChartSpec {
  id: string;
  title: string;
  xTitle: string;
  yTitle: string;
  x: string;
  y: string;
  agg: string;
  kind: ChartKind;
  /** Colour theme id; unknown ids fall back to "default". */
  theme: string;
  /** Optional horizontal reference lines (values in the Y axis unit). */
  lines?: number[];
  /** Whether bars show their value; defaults to true. */
  labels?: boolean;
  /** Whether the series legend is visible; defaults to true. */
  legend?: boolean;
  /** Whether line charts show a marker per point; defaults to true. */
  markers?: boolean;
}

export const CHART_KINDS: { id: ChartKind; label: string }[] = [
  { id: "bar", label: "柱状图" },
  { id: "line", label: "折线图" },
  { id: "pie", label: "饼图" },
];

export function parseChartLines(text: string): number[] {
  const values = text
    .split(/[,;\s]+/)
    .map((part) => Number(part))
    .filter((value) => Number.isFinite(value));
  return [...new Set(values)].sort((a, b) => a - b).slice(0, 5);
}

export function lineY(value: number, max: number, top: number, plotHeight: number): number {
  const scale = Math.abs(value) / Math.max(1, max);
  return top + plotHeight - scale * plotHeight;
}

export function chartY(spec: Pick<ChartSpec, "y" | "agg">): string {
  return `${spec.y}:${spec.agg}`;
}

export function chartKindLabel(kind: string): string {
  return CHART_KINDS.find((entry) => entry.id === kind)?.label ?? "柱状图";
}

export function parseCharts(raw: string | null): ChartSpec[] {
  if (!raw) return [];
  try {
    const value: unknown = JSON.parse(raw);
    if (!Array.isArray(value)) return [];
    return value
      .filter((entry): entry is ChartSpec => {
        if (typeof entry !== "object" || entry === null) return false;
        const chart = entry as Record<string, unknown>;
        return (
          typeof chart.id === "string" &&
          typeof chart.title === "string" &&
          typeof chart.x === "string" &&
          typeof chart.y === "string" &&
          typeof chart.agg === "string" &&
          typeof chart.kind === "string"
        );
      })
      .map((chart) => ({
        ...chart,
        xTitle: typeof chart.xTitle === "string" ? chart.xTitle : chart.x,
        yTitle: typeof chart.yTitle === "string" ? chart.yTitle : chart.y,
        kind: chart.kind === "line" || chart.kind === "pie" ? chart.kind : "bar",
        theme: typeof chart.theme === "string" ? chart.theme : "default",
        ...(Array.isArray(chart.lines)
          ? { lines: (chart.lines as unknown[]).filter((line): line is number => typeof line === "number" && Number.isFinite(line)) }
          : {}),
        ...(typeof chart.labels === "boolean" ? { labels: chart.labels } : {}),
        ...(typeof chart.legend === "boolean" ? { legend: chart.legend } : {}),
        ...(typeof chart.markers === "boolean" ? { markers: chart.markers } : {}),
      }));
  } catch {
    return [];
  }
}

export function serializeCharts(charts: readonly ChartSpec[]): string {
  return JSON.stringify(charts);
}

export function nextChartId(charts: readonly ChartSpec[]): string {
  let index = charts.length + 1;
  while (charts.some((chart) => chart.id === `chart-${index}`)) index += 1;
  return `chart-${index}`;
}

export function chartSummary(spec: ChartSpec): string {
  return `${chartKindLabel(spec.kind)} · ${spec.x} → ${spec.y}:${spec.agg}`;
}
