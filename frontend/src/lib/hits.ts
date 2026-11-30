// Search hits as 0-based row indexes for row highlighting. `/search` returns
// 1-based numbers; this is the only conversion, and a hit set never shrinks
// silently when a narrower search arrives — the caller replaces it explicitly.

export const MAX_HIGHLIGHT_HITS = 500;

export function hitIndexes(rows1based: number[]): number[] {
  return rows1based
    .filter((row) => Number.isInteger(row) && row >= 1)
    .slice(0, MAX_HIGHLIGHT_HITS)
    .map((row) => row - 1);
}

export function isHit(hits: readonly number[], row: number): boolean {
  return hits.includes(row);
}

/** Rows the table is currently showing that also matched: order follows hits. */
export function hitsInWindow(hits: readonly number[], from: number, to: number): number[] {
  return hits.filter((row) => row >= from && row < to);
}
