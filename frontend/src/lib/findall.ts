// "Find all": the search already returns matched row numbers. This turns them
// into a short, clickable list — no extra request, no second search grammar.

export const FIND_ALL_LIMIT = 50;

export interface FindList {
  rows: number[];
  shown: number;
  total: number;
  omitted: number;
}

export function findAllList(hits: readonly number[], limit = FIND_ALL_LIMIT): FindList {
  const shown = Math.min(limit, hits.length);
  return {
    rows: hits.slice(0, shown),
    shown,
    total: hits.length,
    omitted: Math.max(0, hits.length - shown),
  };
}

/** "1,234 hit row(s) · showing the first 50" */
export function findAllSummary(list: FindList, truncated = false): string {
  const total = list.total.toLocaleString();
  if (list.total === 0) return "no hit rows";
  const more = list.omitted === 0 ? "" : ` · showing the first ${list.shown}`;
  return truncated
    ? `≥ ${total} hit row(s)（搜索已截断）${more}`
    : `${total} hit row(s)${more}`;
}

/** 1-based label for a 0-based row index. */
export function findRowLabel(row: number): string {
  return `row ${Math.max(1, row + 1).toLocaleString()}`;
}
