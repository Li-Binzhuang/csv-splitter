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

/** Split on `;`, trim, drop empties, cap. Empty list means "nothing to check". */
export function parseChecks(text: string, max = MAX_CHECKS): string[] {
  return text
    .split(";")
    .map((part) => part.trim())
    .filter((part) => part !== "")
    .slice(0, max);
}

/** `n check(s) · ok/failed` summary for the panel header. */
export function summarize(report: CheckReport): string {
  const base = `${report.checked.toLocaleString()} row(s) checked`;
  if (report.violations.length === 0) {
    return `${base} · ok`;
  }
  return `${base} · ${report.violations.length} violation(s)`;
}
