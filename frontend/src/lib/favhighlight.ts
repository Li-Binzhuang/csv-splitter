// Split a favourite name into matching and non-matching segments for highlighting.

export interface NameSegment {
  text: string;
  hit: boolean;
}

export function highlightName(name: string, query: string): NameSegment[] {
  const q = query.trim().toLowerCase();
  if (q === "") return [{ text: name, hit: false }];
  const lower = name.toLowerCase();
  const out: NameSegment[] = [];
  let i = 0;
  while (i < name.length) {
    const at = lower.indexOf(q, i);
    if (at === -1) {
      out.push({ text: name.slice(i), hit: false });
      break;
    }
    if (at > i) out.push({ text: name.slice(i, at), hit: false });
    out.push({ text: name.slice(at, at + q.length), hit: true });
    i = at + q.length;
  }
  return out;
}

export function highlightCount(query: string): number {
  return query.trim() === "" ? 0 : 1;
}

/** Number of highlighted name segments across all visible favourites. */
export function highlightTotal(favs: readonly { name: string }[], query: string): number {
  if (query.trim() === "") return 0;
  return favs.reduce((sum, fav) => sum + highlightName(fav.name, query).filter((part) => part.hit).length, 0);
}

export function highlightTotalLabel(total: number, query = ""): string {
  if (query.trim() === "") return "";
  return total === 0 ? "高亮 0 处（无命中）" : `高亮 ${total} 处`;
}
