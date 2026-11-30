// Finding navigation: `/search` returns matched row numbers; the table shows one
// hit at a time and needs prev/next plus "k / N" without recomputing anything.

export interface HitPosition {
  /** 1-based position among the hits, or 0 when the current row is not a hit. */
  index: number;
  total: number;
}

export function hitPosition(hits: readonly number[], current: number | null): HitPosition {
  if (current === null) return { index: 0, total: hits.length };
  const index = hits.indexOf(current);
  return { index: index === -1 ? 0 : index + 1, total: hits.length };
}

/** Next hit after `current`, wrapping to the first; null when there are none. */
export function nextHit(hits: readonly number[], current: number | null): number | null {
  if (hits.length === 0) return null;
  if (current === null) return hits[0];
  const index = hits.indexOf(current);
  if (index === -1) {
    const after = hits.find((row) => row > current);
    return after ?? hits[0];
  }
  return hits[(index + 1) % hits.length];
}

/** Previous hit before `current`, wrapping to the last; null when there are none. */
export function prevHit(hits: readonly number[], current: number | null): number | null {
  if (hits.length === 0) return null;
  if (current === null) return hits[hits.length - 1];
  const index = hits.indexOf(current);
  if (index === -1) {
    const before = [...hits].reverse().find((row) => row < current);
    return before ?? hits[hits.length - 1];
  }
  return hits[(index - 1 + hits.length) % hits.length];
}

/** "3 / 12" for the toolbar, or "no hits" when the search found nothing. */
export function hitLabel(position: HitPosition): string {
  return position.total === 0 ? "no hits" : `${position.index || "—"} / ${position.total}`;
}
