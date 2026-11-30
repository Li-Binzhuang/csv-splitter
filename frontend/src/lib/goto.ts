// Go-to-row parsing. The table is 0-based internally while the UI shows 1-based
// row numbers, so the conversion lives here with the clamping.

export interface JumpTarget {
  /** 0-based row index to scroll to. */
  row: number;
  /** The 1-based number the user typed, clamped into the sheet. */
  shown: number;
}

/** `null` for input that is not a positive integer or a sheet with no rows. */
export function parseRowNumber(input: string, total: number): JumpTarget | null {
  const text = input.trim();
  if (text === "") return null;
  if (!/^\d+$/.test(text)) return null;
  const parsed = Number(text);
  if (parsed < 1) return null;
  if (total <= 0) return null;
  const shown = Math.min(parsed, total);
  return { row: shown - 1, shown };
}
