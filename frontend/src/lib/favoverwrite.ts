// Confirmation before overwriting an existing filter favourite. One item.

export function favOverwritePrompt(name: string): string {
  return `已存在筛选收藏「${name}」，继续收藏将覆盖它。`;
}

export function favOverwriteCount(): number {
  return 1;
}
