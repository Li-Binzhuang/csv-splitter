// URL column detection: values are links when they start with http(s) and parse
// as a URL. The panel only collects them; opening/copying is the user's action.

export interface LinkEntry {
  row: number;
  url: string;
}

const HTTP = /^https?:\/\//i;

export function isHttpUrl(value: string): boolean {
  const text = value.trim();
  if (!HTTP.test(text)) return false;
  try {
    const parsed = new URL(text);
    return parsed.protocol === "http:" || parsed.protocol === "https:";
  } catch {
    return false;
  }
}

export function linksInColumn(
  rows: readonly (readonly string[])[],
  columns: readonly string[],
  column: string,
  startRow = 0,
): LinkEntry[] {
  const index = columns.indexOf(column);
  if (index < 0) return [];
  const out: LinkEntry[] = [];
  rows.forEach((row, offset) => {
    const value = row[index] ?? "";
    if (isHttpUrl(value)) out.push({ row: startRow + offset, url: value.trim() });
  });
  return out;
}

/** Columns whose sampled cells contain at least one HTTP URL. */
export function linkColumns(
  rows: readonly (readonly string[])[],
  columns: readonly string[],
): string[] {
  return columns.filter((column) => linksInColumn(rows, columns, column).length > 0);
}

export function linkSummary(links: number, scanned: number): string {
  return `${links} 个 URL（扫描 ${scanned.toLocaleString()} 行）`;
}
