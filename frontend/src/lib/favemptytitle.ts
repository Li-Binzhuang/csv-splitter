// Title prefix for the empty-result sort note.

export function emptySortTitle(): string {
  return "排序说明";
}

export function emptySortTitleCount(summary: string): number {
  return summary === "" ? 0 : 1;
}
