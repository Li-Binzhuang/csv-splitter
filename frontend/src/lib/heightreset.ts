// Row-height reset feedback: mention the height that was cleared, if any.

export function heightResetNotice(previous: number | null): string {
  if (previous === null) return "行高已是默认";
  return `行高已恢复默认（原 ${Math.round(previous)}px）`;
}

export function heightResetDone(previous: number | null): boolean {
  return previous !== null;
}
