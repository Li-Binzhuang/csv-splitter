// Suggestion list for an editing cell: the column's sampled top values, which
// the grid already fetched. Choosing one is still an ordinary journal edit.

export interface SampledTop {
  name: string;
  top: [string, number][];
}

export function suggestValues(
  columns: readonly SampledTop[],
  column: string,
  limit = 20,
): string[] {
  const entry = columns.find((candidate) => candidate.name === column);
  if (!entry) return [];
  const values = new Set<string>();
  for (const [value] of entry.top) {
    const trimmed = value.trim();
    if (trimmed.length > 0 && trimmed.length <= 200) values.add(value);
    if (values.size >= limit) break;
  }
  return [...values];
}

export function suggestHint(count: number): string {
  return count === 0 ? "本列暂无候选" : `本列 ${count} 个候选（可手输）`;
}
