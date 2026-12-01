// Live resize badge text. Pure formatting; the grid owns the pointer position.

export function widthHint(column: string, width: number): string {
  return `${column} · ${Math.round(width)}px`;
}

export function heightHint(height: number): string {
  return `行高 · ${Math.round(height)}px`;
}

export function resizeHintCount(hints: readonly string[]): number {
  return hints.length;
}
