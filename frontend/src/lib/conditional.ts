// Conditional formatting: a rule is (column, comparison, value) → colour. The
// grid paints matching cells; values are never rewritten and nothing is sent to
// the backend.

export type RuleOp = "=" | "!=" | ">" | ">=" | "<" | "<=" | "~" | "empty" | "notempty";

export interface RuleOpOption {
  token: RuleOp;
  label: string;
  needsValue: boolean;
}

export const RULE_OPS: RuleOpOption[] = [
  { token: "=", label: "=", needsValue: true },
  { token: "!=", label: "≠", needsValue: true },
  { token: ">", label: ">", needsValue: true },
  { token: ">=", label: "≥", needsValue: true },
  { token: "<", label: "<", needsValue: true },
  { token: "<=", label: "≤", needsValue: true },
  { token: "~", label: "包含", needsValue: true },
  { token: "empty", label: "为空", needsValue: false },
  { token: "notempty", label: "非空", needsValue: false },
];

export interface FormatRule {
  id: string;
  column: string;
  op: RuleOp;
  value: string;
  color: string;
}

/** Preset swatches keep the dialog to one click; text is readable in both themes. */
export const RULE_COLORS = [
  { id: "red", label: "红", value: "#ffd6d6" },
  { id: "amber", label: "橙", value: "#ffe6bf" },
  { id: "green", label: "绿", value: "#d8f2d8" },
  { id: "blue", label: "蓝", value: "#d8e9ff" },
  { id: "purple", label: "紫", value: "#ecd8ff" },
  { id: "grey", label: "灰", value: "#e6e6e6" },
];

export function ruleOp(token: string): RuleOpOption | null {
  return RULE_OPS.find((entry) => entry.token === token) ?? null;
}

function numeric(text: string): number | null {
  const trimmed = text.trim().replace(/,/g, "");
  if (trimmed === "") return null;
  const parsed = Number(trimmed);
  return Number.isFinite(parsed) ? parsed : null;
}

/** One rule against one cell value; empty means the cell is blank. */
export function matches(rule: Pick<FormatRule, "op" | "value">, cell: string): boolean {
  const empty = cell.trim() === "";
  if (rule.op === "empty") return empty;
  if (rule.op === "notempty") return !empty;
  if (rule.op === "~") return !empty && cell.includes(rule.value);
  const left = numeric(cell);
  const right = numeric(rule.value);
  if (left !== null && right !== null) {
    switch (rule.op) {
      case "=":
        return left === right;
      case "!=":
        return left !== right;
      case ">":
        return left > right;
      case ">=":
        return left >= right;
      case "<":
        return left < right;
      case "<=":
        return left <= right;
      default:
        return false;
    }
  }
  if (rule.op === "=") return cell === rule.value;
  if (rule.op === "!=") return cell !== rule.value;
  return false;
}

/** First matching colour for a cell, or null. Rules are evaluated in order. */
export function colorFor(rules: FormatRule[], column: string, cell: string): string | null {
  for (const rule of rules) {
    if (rule.column === column && matches(rule, cell)) return rule.color;
  }
  return null;
}

export function removeRule(rules: FormatRule[], id: string): FormatRule[] {
  return rules.filter((rule) => rule.id !== id);
}

export function addRule(rules: FormatRule[], rule: FormatRule): FormatRule[] {
  return [...rules, rule];
}
