// Confirmation before deleting a named view. One item per deletion.

export function deleteViewPrompt(name: string): string {
  return `将删除视图「${name}」，此操作不可撤销。`;
}

export function deleteViewItemCount(): number {
  return 1;
}

export function deleteViewDone(name: string): string {
  return `已删除视图「${name}」`;
}
