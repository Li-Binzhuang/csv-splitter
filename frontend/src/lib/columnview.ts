// Column overview: labels for the sampled profile. `/stats` reports `unique`
// among sampled rows; `/analyze` reports exact `distinct`. The page always says
// which one it is showing instead of mixing two different numbers.

export interface ColumnRow {
  name: string;
  kind: string;
  empty: number;
  distinct: number;
  sampled: number;
  exact: boolean;
  truncated?: boolean;
  top: [string, number][];
}

/** "number", "text", "date", … — unknown kinds are shown as-is. */
export function kindLabel(kind: string | undefined): string {
  if (!kind || kind === "unknown") return "text";
  return kind;
}

/** "48,648 / 50,000 sampled" — never claims the sampled number is the whole column. */
export function distinctLabel(row: ColumnRow): string {
  const distinct = row.distinct.toLocaleString();
  if (!row.exact) return `${distinct} / ${row.sampled.toLocaleString()} sampled`;
  return row.truncated ? `≥${distinct} distinct (capped)` : `${distinct} distinct`;
}

export function emptyLabel(row: ColumnRow, totalRows: number): string {
  if (row.empty === 0) return "none";
  const share = totalRows > 0 ? (row.empty / totalRows) * 100 : 0;
  return `${row.empty.toLocaleString()} (${share.toFixed(1)}%)`;
}

export function topLabel(row: ColumnRow, limit = 2): string {
  if (row.top.length === 0) return "—";
  return row.top
    .slice(0, limit)
    .map(([value, count]) => `${value}×${count}`)
    .join(" · ");
}

/** Columns whose name contains the query, case-insensitive; empty query shows all. */
export function filterColumns(rows: ColumnRow[], query: string): ColumnRow[] {
  const needle = query.trim().toLowerCase();
  if (needle === "") return rows;
  return rows.filter((row) => row.name.toLowerCase().includes(needle));
}
