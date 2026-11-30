// IQR outlier bounds and SQL helpers. Quartiles are computed by the backend in
// one SQL query; this module only turns q1/q3 into display bounds and predicates.

export interface OutlierBounds {
  lower: number;
  upper: number;
}

export function iqrBounds(q1: number, q3: number, factor = 1.5): OutlierBounds | null {
  if (!Number.isFinite(q1) || !Number.isFinite(q3) || q3 < q1) return null;
  const iqr = q3 - q1;
  return { lower: q1 - factor * iqr, upper: q3 + factor * iqr };
}

export function isOutlier(value: number, bounds: OutlierBounds): boolean {
  return Number.isFinite(value) && (value < bounds.lower || value > bounds.upper);
}

export function countOutliers(values: readonly number[], bounds: OutlierBounds): number {
  return values.filter((value) => isOutlier(value, bounds)).length;
}

export function quartileSql(column: string): string {
  const ident = `"${column.replace(/"/g, '""')}"`;
  return [
    `SELECT quantile_cont(TRY_CAST(${ident} AS DOUBLE), 0.25) AS q1,`,
    `quantile_cont(TRY_CAST(${ident} AS DOUBLE), 0.75) AS q3 FROM t`,
  ].join(" ");
}

export function outlierCountSql(column: string, bounds: OutlierBounds): string {
  const ident = `"${column.replace(/"/g, '""')}"`;
  return [
    `SELECT COUNT(*) AS outliers FROM t WHERE`,
    `TRY_CAST(${ident} AS DOUBLE) < ${bounds.lower}`,
    `OR TRY_CAST(${ident} AS DOUBLE) > ${bounds.upper}`,
  ].join(" ");
}

export function boundsLabel(bounds: OutlierBounds): string {
  return `正常范围 ${bounds.lower.toFixed(1)} – ${bounds.upper.toFixed(1)}（1.5×IQR）`;
}
