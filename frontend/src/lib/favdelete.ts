// Confirmation before deleting a saved filter set. One item per deletion.

export function favDeletePrompt(name: string): string {
  return `将删除筛选收藏「${name}」，此操作不可撤销。`;
}

export function favDeleteCount(): number {
  return 1;
}
