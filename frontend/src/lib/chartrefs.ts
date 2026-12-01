// Reference-line badge on chart cards: one marker per configured horizontal
// line, so hidden/clipped lines still have a visible count.

export function refLineCount(lines: readonly number[] | undefined): number {
  return Array.isArray(lines) ? lines.length : 0;
}

export function refLineSummary(lines: readonly number[] | undefined): string {
  const count = refLineCount(lines);
  return count === 0 ? "无参考线" : `${count} 条参考线`;
}

export function refBadgeLabel(lines: readonly number[] | undefined): string {
  return refLineCount(lines) === 0 ? "" : `参考线 ${refLineCount(lines)}`;
}
