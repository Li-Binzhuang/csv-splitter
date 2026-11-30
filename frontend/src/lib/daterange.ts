// Date-range helper for the filter builder: two comparison clauses, inclusive
// on both ends. The backend decides how dates compare; this only builds text.

export interface DateColumn {
  name: string;
  kind: string;
}

const ISO_DATE = /^\d{4}-\d{2}-\d{2}$/;

export function isIsoDate(value: string): boolean {
    if (!ISO_DATE.test(value)) return false;
    const stamp = Date.parse(`${value}T00:00:00Z`);
    if (Number.isNaN(stamp)) return false;
    return new Date(stamp).toISOString().slice(0, 10) === value;
}

export function dateColumns(columns: readonly DateColumn[]): string[] {
  return columns
    .filter((column) => {
      const kind = column.kind.toLowerCase();
      return kind === "date" || kind === "mixed" || /date|time|ts$|日期|时间/i.test(column.name);
    })
    .map((column) => column.name);
}

export function dateRangeClauses(column: string, start: string, end: string): string[] {
  if (!column.trim()) return [];
  const clauses: string[] = [];
  if (start.trim()) {
    if (!isIsoDate(start.trim())) return [];
    clauses.push(`${column}>=${start.trim()}`);
  }
  if (end.trim()) {
    if (!isIsoDate(end.trim())) return [];
    clauses.push(`${column}<=${end.trim()}`);
  }
  if (clauses.length === 2 && start.trim() > end.trim()) return [];
  return clauses;
}

export function rangeHint(start: string, end: string): string {
  if (!start && !end) return "选择起止日期后应用";
  if (start && end && start > end) return "起始日期晚于结束日期";
  return `${start || "最早"} 至 ${end || "最晚"}（含两端）`;
}
