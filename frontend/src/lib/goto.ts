// Go-to-row parsing. The table is 0-based internally while the UI shows 1-based
// row numbers, so the conversion lives here with the clamping.

import { parseAddress } from "./grid.ts";

export interface JumpTarget {
  /** 0-based row index to scroll to. */
  row: number;
  /** The 1-based number the user typed, clamped into the sheet. */
  shown: number;
  /** 0-based column when the user typed a cell address such as `A42`. */
  col: number | null;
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
  return { row: shown - 1, shown, col: null };
}

/** `42`, `A42` — a row number, or a cell address (Excel-style).
 * The address forms go through `parseAddress` so the header offset stays in one
 * place: row 2 of the file is the first data row, exactly like the grid shows. */
export function parseJump(input: string, total: number, columnCount = Number.MAX_SAFE_INTEGER): JumpTarget | null {
  const text = input.trim();
  if (/^\d+$/.test(text)) {
    return parseRowNumber(text, total);
  }
  const address = parseAddress(text);
  if (!address || total <= 0 || address.col >= columnCount) return null;
  const shown = Math.min(address.row + 1, total);
  return { row: shown - 1, shown, col: address.col };
}
