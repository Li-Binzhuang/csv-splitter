// Histogram bins for a numeric column. The bucket counts come from one SQL
// GROUP BY executed by the backend; this file only prepares bin edges and SQL.

export interface BinEdge {
  from: number;
  to: number;
}

export function binEdges(min: number, max: number, bins: number): BinEdge[] {
  const count = Math.max(1, Math.trunc(bins));
  if (!Number.isFinite(min) || !Number.isFinite(max) || max <= min) {
    return [{ from: min, to: min }];
  }
  const width = (max - min) / count;
  return Array.from({ length: count }, (_, index) => ({
    from: index === 0 ? min : min + width * index,
    to: index === count - 1 ? max : min + width * (index + 1),
  }));
}

function quoteIdent(name: string): string {
  return `"${name.replace(/"/g, '""')}"`;
}

export function histogramSql(column: string, min: number, max: number, bins: number): string {
  const count = Math.max(1, Math.trunc(bins));
  const ident = quoteIdent(column);
  if (!Number.isFinite(min) || !Number.isFinite(max) || max <= min) {
    return `SELECT 0 AS bin, COUNT(*) AS count FROM t WHERE TRY_CAST(${ident} AS DOUBLE) IS NOT NULL GROUP BY 1`;
  }
  const width = (max - min) / count;
  return [
    `SELECT CAST(LEAST(${count - 1}, FLOOR((TRY_CAST(${ident} AS DOUBLE) - (${min})) / (${width}))) AS INTEGER) AS bin,`,
    "COUNT(*) AS count",
    "FROM t",
    `WHERE TRY_CAST(${ident} AS DOUBLE) IS NOT NULL`,
    "GROUP BY 1 ORDER BY 1",
  ].join(" ");
}

export function sumCounts(rows: readonly (readonly string[])[]): number {
  let total = 0;
  for (const row of rows) {
    const value = Number(row[1]);
    if (Number.isFinite(value)) total += value;
  }
  return total;
}

export function histogramLabel(min: number, max: number, bins: number): string {
  return `${bins} 桶 · 范围 ${min.toLocaleString()} – ${max.toLocaleString()}`;
}
