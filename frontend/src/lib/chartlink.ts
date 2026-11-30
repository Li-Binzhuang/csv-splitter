// Chart-to-grid highlighting: rows whose category cell equals the picked value.
// This is a view-only overlay; filters and the journal are untouched.

export interface HighlightPick {
  column: string;
  value: string;
  matched: number;
}

export function rowMatches(
  values: readonly string[],
  columns: readonly string[],
  pick: Pick<HighlightPick, "column" | "value">,
): boolean {
  const index = columns.indexOf(pick.column);
  if (index < 0) return false;
  return values[index] === pick.value;
}

export function highlightMessage(pick: HighlightPick): string {
  return `已高亮 ${pick.matched.toLocaleString()} 行（列 ${pick.column} = ${pick.value}）；筛选条件未变，Shift+点击图表可筛选`;
}

export function clearHighlightMessage(): string {
  return "已清除图表高亮";
}
