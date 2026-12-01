// Frozen-row feedback: the table only scrolls below the pinned top rows, so the
// footer says how many are pinned.

export function freezeLabel(rows: number): string {
  return rows === 0 ? "未冻结行" : `冻结 ${rows} 行`;
}

export function freezeField(rows: number): string {
  return freezeLabel(rows);
}

export function freezeCount(frozenRows: number[] | number): number {
  return Array.isArray(frozenRows) ? frozenRows.length : Math.max(0, frozenRows);
}
