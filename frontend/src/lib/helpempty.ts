// Four sections, one empty state. When a query matches nothing the panel used to show four blank tables and a
// count reading 「0 / 53 条快捷键」 — the reader cannot tell "your words matched nothing" from "this panel is broken".
//
// The sentence names the way out (a shorter word) and offers the one thing that always helps: clear the search.

/** The sentence shown when the search matched nothing, or null when there is something to show. */
export function emptyHelpNotice(matched: number, total: number, query: string): string | null {
  if (matched > 0 || total === 0) return null;
  const trimmed = query.trim();
  if (trimmed === "") return null;
  return `没有找到和「${trimmed}」有关的内容——试试更短的词，或者清空搜索看全部 ${total} 条`;
}
