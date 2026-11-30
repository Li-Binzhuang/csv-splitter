// Jumping to a row by its stable key. `/rows?keys=` answers where the key lives
// now; a key that vanished means the sheet changed under the viewport.

import type { RowsByKeysResponse } from "./api";

/** Accept "b:12", "v:3" and a bare number (treated as a base key). */
export function parseKeyInput(raw: string): string | null {
  const text = raw.trim();
  if (text === "") return null;
  if (/^[bv]:\d+$/.test(text)) return text;
  if (/^\d+$/.test(text)) return `b:${text}`;
  return null;
}

export type LocateResult =
  | { kind: "found"; row: number; message: string }
  | { kind: "missing"; message: string };

/** Turn a keys lookup into the notice text and the 0-based row to reveal. */
export function locateResult(located: RowsByKeysResponse, key: string): LocateResult {
  const row = located.rowNumbers[0];
  if (located.missing.length > 0 || row === undefined) {
    return { kind: "missing", message: `${key} is not in this sheet (missing)` };
  }
  return { kind: "found", row: row - 1, message: `${key} is at row ${row} now` };
}
