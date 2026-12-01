// Closing the favourites dialog while an import preview is pending needs a
// second confirmation, mirroring the destructive-edit pattern.

export function needsCloseConfirm(pending: number): boolean {
  return pending > 0;
}

export function closePrompt(pending: number): string {
  return `还有 ${pending} 条收藏待确认导入，确定关闭？`;
}

export function closeConfirmCount(pending: number): number {
  return needsCloseConfirm(pending) ? 1 : 0;
}
