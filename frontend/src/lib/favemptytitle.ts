// Title prefix for the empty-result sort note.

export function emptySortTitle(): string {
  return "排序说明";
}

export function emptySortTitleCount(summary: string): number {
  return summary === "" ? 0 : 1;
}

/** The sort note renders as its own paragraph when present. */
export function emptySortParagraphCount(summary: string): number {
  return summary === "" ? 0 : 1;
}
