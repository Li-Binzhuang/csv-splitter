// Commit feedback after a width drag ends: the live badge disappears, so the
// final width is echoed once in the notice line.

export interface ResizeCommit {
  column: string;
  width: number;
}

export function commitHint(commit: ResizeCommit): string {
  return `${commit.column} 宽度已保存 · ${Math.round(commit.width)}px`;
}

export function commitCount(commits: readonly ResizeCommit[]): number {
  return commits.length;
}
