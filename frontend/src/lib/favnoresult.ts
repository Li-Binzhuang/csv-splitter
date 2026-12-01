// Empty search state names the query so the user sees what failed.

export function noResultMessage(query: string): string {
  const q = query.trim();
  return q === "" ? "没有匹配的收藏。" : `没有匹配「${q}」的收藏，换个名称试试。`;
}

export function noResultTermCount(query: string): number {
  return query.trim() === "" ? 0 : 1;
}
