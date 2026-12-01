// Chart data table: the numbers behind a chart, listed under the graphic. One row
// per category/value pair — the same points the bars or slices are drawn from.

export const CHART_TABLE_KEY = "csvx.charttable.v1";
/** Rows shown under a chart before the table is cut off. */
export const TABLE_ROW_LIMIT = 12;

export interface TableRow {
  category: string;
  value: number;
  /** Share of the (absolute) total, 0–1; 0 when the total is 0. */
  share: number;
}

export function parseTable(raw: string | null): boolean {
  return raw === "on" || raw === "true" || raw === "1";
}

export function serializeTable(on: boolean): string {
  return on ? "on" : "off";
}

export function tableLabel(on: boolean): string {
  return on ? "隐藏数据表" : "显示数据表";
}

/**
 * The rows for one series. A missing point counts as no row; the count would lie
 * if it claimed a value the chart did not draw.
 */
export function tableRows(
  categories: readonly string[],
  points: readonly (number | null | undefined)[],
  limit = TABLE_ROW_LIMIT,
): TableRow[] {
  const total = points.reduce<number>((sum, point) => sum + Math.abs(point ?? 0), 0);
  const rows: TableRow[] = [];
  const count = Math.min(categories.length, points.length, Math.max(0, limit));
  for (let index = 0; index < count; index += 1) {
    const raw = points[index];
    if (raw === null || raw === undefined || !Number.isFinite(raw)) continue;
    rows.push({
      category: categories[index] ?? "",
      value: raw,
      share: total === 0 ? 0 : Math.abs(raw) / total,
    });
  }
  return rows;
}

/** "数据表 12 行（共 37 点）" — what the toggle reports. */
export function tableSummary(shown: number, totalPoints: number): string {
  if (totalPoints === 0) return "没有可列出的数据点";
  if (shown >= totalPoints) return `数据表 ${totalPoints} 行`;
  return `数据表 ${shown} 行（共 ${totalPoints} 点，其余略）`;
}

/** "35.2%" for the share column. */
export function shareLabel(share: number): string {
  if (!Number.isFinite(share) || share <= 0) return "0%";
  return `${(share * 100).toFixed(1)}%`;
}

/** "89,998.00" — two decimals for money-like series, none for counts. */
export function valueLabel(value: number): string {
  if (!Number.isFinite(value)) return "0";
  return Number.isInteger(value) ? value.toLocaleString() : value.toFixed(2);
}

export function loadTable(): boolean {
  try {
    return parseTable(globalThis.localStorage?.getItem(CHART_TABLE_KEY) ?? null);
  } catch {
    return false;
  }
}

export function saveTable(on: boolean): void {
  try {
    globalThis.localStorage?.setItem(CHART_TABLE_KEY, serializeTable(on));
  } catch {
    // The preference stays for this session.
  }
}
