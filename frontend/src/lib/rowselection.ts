// Row selection: click toggles a row, shift-click selects the range from the
// last anchor. Selection is presentation state; exporting reads backend rows.

export function toggleRow(selected: ReadonlySet<number>, row: number): Set<number> {
  const next = new Set(selected);
  if (next.has(row)) next.delete(row);
  else next.add(row);
  return next;
}

export function toggleRange(
  selected: ReadonlySet<number>,
  anchor: number,
  row: number,
): Set<number> {
  const next = new Set(selected);
  const from = Math.min(anchor, row);
  const to = Math.max(anchor, row);
  for (let index = from; index <= to; index += 1) next.add(index);
  return next;
}

export function selectedSorted(selected: ReadonlySet<number>): number[] {
  return [...selected].sort((a, b) => a - b);
}

export function selectionSummary(selected: ReadonlySet<number>): string {
  return selected.size === 0 ? "未选择行" : `已选 ${selected.size} 行`;
}

export function exportSelectionRows(
  selected: ReadonlySet<number>,
  fetchedStart: number,
  fetched: readonly (readonly string[])[],
): (readonly string[])[] {
  return selectedSorted(selected)
    .map((row) => fetched[row - fetchedStart])
    .filter((row): row is readonly string[] => row !== undefined);
}
