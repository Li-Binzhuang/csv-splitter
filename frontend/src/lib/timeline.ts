// Timeline data from one backend group-by: each date group becomes one marker.
// The counts are computed by /groupby; this module only orders and sums them.
// Non-date group keys are ignored so the timeline shows real date events.

export interface TimelinePoint {
  date: string;
  count: number;
}

export function timelinePoints(rows: readonly (readonly string[])[]): TimelinePoint[] {
  const points: TimelinePoint[] = [];
  for (const row of rows) {
    const date = (row[0] ?? "").trim();
    const count = Number(row[1] ?? "");
    if (!/^\d{4}-\d{2}-\d{2}/.test(date) || !Number.isFinite(count)) continue;
    points.push({ date, count });
  }
  return points.sort((a, b) => a.date.localeCompare(b.date));
}

export function timelineTotal(points: readonly TimelinePoint[]): number {
  return points.reduce((total, point) => total + point.count, 0);
}

export function timelineSpan(points: readonly TimelinePoint[]): string {
  if (points.length === 0) return "没有日期分组";
  return `${points[0].date} → ${points[points.length - 1].date} · ${points.length} 组`;
}

export function timelineWidth(count: number, max: number, min = 6, span = 36): number {
  if (max <= 0) return min;
  return Math.max(min, Math.round((count / max) * span + min));
}
