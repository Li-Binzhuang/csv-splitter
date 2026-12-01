// Row jump: accepts a 1-based row number, clamps it into the sheet and returns
// the zero-based row that should become the first visible row.

export function parseRowNumber(text: string, total: number): number | null {
  const value = Number(text.trim());
  if (!Number.isFinite(value) || total <= 0) return null;
  const row = Math.floor(value);
  if (row < 1) return 1;
  if (row > total) return total;
  return row;
}

export function rowJumpTarget(text: string, total: number): number | null {
  const row = parseRowNumber(text, total);
  return row === null ? null : row - 1;
}

export function rowJumpLabel(row: number | null, total: number): string {
  return row === null ? `行号 1–${total}` : `行 ${row} / ${total}`;
}
