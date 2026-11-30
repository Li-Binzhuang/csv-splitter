// Footer text for the table. Everything here is a label for numbers the backend
// already returned; nothing is recalculated.

export interface SummaryInput {
  total: number;
  columns: number;
  matched: number | null;
  where: string;
  order: string;
  operations: number;
  edited: boolean;
}

export function summaryLine(input: SummaryInput): string {
  const parts: string[] = [
    `${input.total.toLocaleString()} rows`,
    `${input.columns} column${input.columns === 1 ? "" : "s"}`,
  ];
  if (input.where) {
    const matched = input.matched === null ? "?" : input.matched.toLocaleString();
    parts.push(`filtered ${matched}`);
  }
  if (input.order) parts.push(`order ${input.order}`);
  if (input.edited && input.operations > 0) {
    parts.push(`${input.operations} edit${input.operations === 1 ? "" : "s"} in journal`);
  }
  return parts.join(" · ");
}
