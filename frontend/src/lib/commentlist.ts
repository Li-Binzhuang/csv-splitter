// Read-only view over cell notes: flatten a sheet's A1-addressed store into
// rows/columns that the panel can jump to and filter by text.

import { parseAddress } from "./grid.ts";

export interface CommentEntry {
  address: string;
  row: number;
  col: number;
  text: string;
}

export function commentEntries(
  store: Record<string, Record<string, string> | undefined>,
  path: string,
): CommentEntry[] {
  const notes = store[path] ?? {};
  const out: CommentEntry[] = [];
  for (const [address, text] of Object.entries(notes)) {
    const parsed = parseAddress(address);
    if (!parsed || !text.trim()) continue;
    out.push({ address, row: parsed.row, col: parsed.col, text });
  }
  return out.sort((a, b) => a.row - b.row || a.col - b.col);
}

export function filterComments(entries: CommentEntry[], query: string): CommentEntry[] {
  const term = query.trim().toLowerCase();
  if (!term) return entries;
  return entries.filter(
    (entry) => entry.text.toLowerCase().includes(term) || entry.address.toLowerCase().includes(term),
  );
}
