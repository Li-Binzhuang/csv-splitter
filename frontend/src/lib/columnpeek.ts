// A quick look at one column: the first N rows the backend returns, with a
// small summary. This is a read-only sampling view, not a computation.

export const PEEK_LIMIT = 100;

export interface PeekSummary {
  total: number;
  filled: number;
  blank: number;
  longest: string;
}

export function peekSummary(values: readonly string[]): PeekSummary {
  let filled = 0;
  let longest = "";
  for (const value of values) {
    if (value.trim() !== "") filled += 1;
    if (value.length > longest.length) longest = value;
  }
  return {
    total: values.length,
    filled,
    blank: values.length - filled,
    longest,
  };
}

export function peekTitle(column: string, count = PEEK_LIMIT): string {
  return `${column} · 前 ${count} 行`;
}

export function peekSummaryLine(summary: PeekSummary): string {
  const base = `${summary.total} 行 · 非空 ${summary.filled} · 空 ${summary.blank}`;
  if (summary.longest === "") return base;
  const longest = summary.longest.length > 24 ? `${summary.longest.slice(0, 21)}…` : summary.longest;
  return `${base} · 最长 ${summary.longest.length} 字（${longest}）`;
}
