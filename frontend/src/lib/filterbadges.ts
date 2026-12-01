// Per-chip matched counts. Each count comes from a single /filter call; the
// browser never evaluates a clause itself.

export type ClauseCounts = Record<string, number>;

export function badgeText(counts: ClauseCounts, clause: string): string {
  const value = counts[clause];
  return value === undefined ? "…" : value.toLocaleString("en-US");
}

export function badgeCount(counts: ClauseCounts, clauses: readonly string[]): number {
  return clauses.filter((clause) => counts[clause] !== undefined).length;
}

export function countsFromPairs(pairs: readonly (readonly [string, number | null])[]): ClauseCounts {
  const counts: ClauseCounts = {};
  for (const [clause, value] of pairs) {
    if (value !== null && Number.isFinite(value)) counts[clause] = value;
  }
  return counts;
}
