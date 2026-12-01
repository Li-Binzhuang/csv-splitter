// Comment search highlighting. Pure string split; the dialog renders <mark>
// for the matched runs. No HTML is generated here.

export interface HighlightPart {
  text: string;
  hit: boolean;
}

export function highlightParts(text: string, query: string): HighlightPart[] {
  const needle = query.trim();
  if (needle === "") return [{ text, hit: false }];
  const parts: HighlightPart[] = [];
  const lower = text.toLowerCase();
  const target = needle.toLowerCase();
  let at = 0;
  while (at <= text.length) {
    const found = lower.indexOf(target, at);
    if (found === -1) {
      if (at < text.length) parts.push({ text: text.slice(at), hit: false });
      break;
    }
    if (found > at) parts.push({ text: text.slice(at, found), hit: false });
    parts.push({ text: text.slice(found, found + needle.length), hit: true });
    at = found + needle.length;
  }
  return parts;
}

export function highlightCount(entries: readonly { text: string }[], query: string): number {
  const needle = query.trim().toLowerCase();
  if (needle === "") return 0;
  return entries.filter((entry) => entry.text.toLowerCase().includes(needle)).length;
}
