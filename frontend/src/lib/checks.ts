// Validation checks for `/validate`: the backend parses each rule and scans the
// sheet; the panel only splits the textarea and summarizes the report.

export const MAX_CHECKS = 32;

export interface CheckReport {
  rows: number;
  checked: number;
  partial: boolean;
  truncated: boolean;
  ok: boolean;
  violations: { row: number; column: string; rule: string; value: string }[];
  counts: { rule: string; count: number }[];
  columns: string[];
}

/** Split on `;`, trim, drop empties, cap. Empty list means "没有可检查的规则". */
export function parseChecks(text: string, max = MAX_CHECKS): string[] {
  return text
    .split(";")
    .map((part) => part.trim())
    .filter((part) => part !== "")
    .slice(0, max);
}

/** 「已检查 2,000 行 · 通过」 summary for the panel header. */
export function summarize(report: CheckReport): string {
  const base = `已检查 ${report.checked.toLocaleString()} 行`;
  if (report.violations.length === 0) {
    return `${base} · 通过`;
  }
  return `${base} · ${report.violations.length} 处不合规`;
}
