// Named-view count labels: one entry per saved view for this sheet.

export function viewCountLine(count: number): string {
  return count === 0 ? "无已保存视图" : `${count} 个已保存视图`;
}

export function viewSelectLabel(count: number): string {
  return count === 0 ? "无保存视图" : `选择已保存视图（${count}）`;
}

export function viewOptionCount(options: readonly string[]): number {
  return options.length;
}
