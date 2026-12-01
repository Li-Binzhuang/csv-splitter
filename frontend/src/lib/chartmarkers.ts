// Line-chart point markers. One circle per backend point; the count is the
// number of points the backend returned, zero included.

export function markerCount(points: readonly unknown[]): number {
  return points.length;
}

export function markerRadius(points: number): number {
  return points > 20 ? 1.8 : 2.5;
}

export function markerSummary(seriesCount: number, points: number): string {
  return `${seriesCount} 条线 · 每线 ${points} 点`;
}
