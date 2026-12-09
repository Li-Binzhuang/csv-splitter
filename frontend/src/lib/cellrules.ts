// Cell-level validation rules saved per sheet. Checks reuse the same tokens as
// /validate (`column:rule`, `column>=value`), but the checks run locally only to
// warn while editing; the backend remains the single validator.

import { isIsoDate } from "./daterange.ts";

export const CELL_RULES_V1 = "csvx.cellrules.v1";

export interface CellRule {
  column: string;
  kind: string;
  value: string;
}

export type CellRuleStore = Record<string, string[]>;

export function parseCellRule(check: string): CellRule | null {
  // Storage keyed by sheet can outlive a shape change, and a browser that was edited by
  // hand can hold anything. A malformed entry must be skipped, not thrown at the reader as
  // `e.trim is not a function` in the middle of writing a cell.
  if (typeof check !== "string") return null;
  const text = check.trim();
  if (!text) return null;
  const numeric = text.match(/^(.+?)(>=|<=|>|<|=)(.+)$/);
  if (numeric) {
    return { column: numeric[1].trim(), kind: numeric[2], value: numeric[3].trim() };
  }
  const colon = text.match(/^(.+?):(.+)$/);
  if (colon) return { column: colon[1].trim(), kind: colon[2].trim(), value: "" };
  return null;
}

export function ruleViolation(value: string, rule: CellRule): string | null {
  const text = value.trim();
  if (rule.kind === "not-empty" && text === "") return "不能为空";
  if (rule.kind === "numeric" && (text === "" || !Number.isFinite(Number(text)))) return "必须是数字";
  if (rule.kind === "int" && !Number.isInteger(Number(text))) return "必须是整数";
  if (rule.kind === "date" && !isIsoDate(text)) return "必须是日期（YYYY-MM-DD）";
  if (rule.kind === "unique") return null;
  if (![">=", ">", "<=", "<", "="].includes(rule.kind)) return null;
  const left = Number(text);
  const right = Number(rule.value);
  if (text === "" || !Number.isFinite(left) || !Number.isFinite(right)) return `必须满足 ${rule.kind}${rule.value}`;
  const ok =
    rule.kind === ">=" ? left >= right
    : rule.kind === ">" ? left > right
    : rule.kind === "<=" ? left <= right
    : rule.kind === "<" ? left < right
    : left === right;
  return ok ? null : `必须满足 ${rule.kind}${rule.value}`;
}

export function warningsFor(value: string, checks: readonly string[], column: string): string[] {
  const rules = checks
    .map(parseCellRule)
    .filter((rule): rule is CellRule => rule !== null && rule.column === column);
  return rules
    .map((rule) => ruleViolation(value, rule))
    .filter((message): message is string => message !== null);
}

/** Violations across rows; `unique` counts every duplicate after the first. */
export function countViolations(
  rows: readonly (readonly string[])[],
  columns: readonly string[],
  checks: readonly string[],
): number {
  let total = 0;
  for (const check of checks) {
    const rule = parseCellRule(check);
    if (!rule) continue;
    const index = columns.indexOf(rule.column);
    if (index < 0) continue;
    if (rule.kind === "unique") {
      const seen = new Set<string>();
      for (const row of rows) {
        const value = (row[index] ?? "").trim();
        if (seen.has(value)) total += 1;
        else seen.add(value);
      }
      continue;
    }
    for (const row of rows) {
      if (ruleViolation(row[index] ?? "", rule)) total += 1;
    }
  }
  return total;
}
