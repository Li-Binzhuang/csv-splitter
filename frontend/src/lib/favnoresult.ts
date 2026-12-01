// Empty search state names the query so the user sees what failed.

export function noResultMessage(query: string, total = 0): string {
  const q = query.trim();
  const head = q === "" ? "没有匹配的收藏。" : `没有匹配「${q}」的收藏，换个名称试试。`;
  return total > 0 ? `${head}共 ${total} 条收藏。` : head;
}

export function noResultTermCount(query: string): number {
  return query.trim() === "" ? 0 : 1;
}
