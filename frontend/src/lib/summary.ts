// Footer text for the table. Everything here is a label for numbers the backend
// already returned; nothing is recalculated.
//
// Chinese, like the rest of the interface. The row/column counts already appear in the
// line above ("共 625,000 行"), so repeating them here in English only added noise and a
// language switch in the middle of a sentence.

export interface SummaryInput {
  total: number;
  columns: number;
  matched: number | null;
  where: string;
  order: string;
  operations: number;
  edited: boolean;
}

/**
 * `amount:desc,note:asc` is what the URL carries; a user never typed it and should not
 * have to read it. Say the same thing in words.
 */
export function orderLabel(order: string): string {
  const parts = order
    .split(",")
    .map((part) => part.trim())
    .filter(Boolean)
    .map((part) => {
      const [column, direction] = part.split(":");
      return `${column} ${(direction ?? "asc").toLowerCase() === "desc" ? "降序" : "升序"}`;
    });
  return parts.join("，");
}

/** "已筛选 625,000 行 · 已排序 amount 降序 · 2 次编辑" — empty for a plain, untouched sheet. */
export function summaryLine(input: SummaryInput): string {
  const parts: string[] = [];
  if (input.where) {
    const matched = input.matched === null ? "?" : input.matched.toLocaleString();
    parts.push(`已筛选 ${matched} 行`);
  }
  if (input.order) parts.push(`已排序 ${orderLabel(input.order)}`);
  if (input.edited && input.operations > 0) {
    parts.push(`${input.operations} 次编辑`);
  }
  return parts.join(" · ");
}
