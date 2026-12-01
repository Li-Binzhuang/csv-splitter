// Row-height drag commit: echo the saved height once the live badge disappears.

export function heightCommitHint(height: number): string {
  return `行高已保存 · ${Math.round(height)}px`;
}

export function heightCommitCount(heights: readonly number[]): number {
  return heights.length;
}
