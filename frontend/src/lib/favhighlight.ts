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
