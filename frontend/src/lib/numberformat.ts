// Column number formats: display-only. The backend value is what is stored and
// what edits write; this module decides how the cell reads.

export type NumberStyle = "plain" | "thousands" | "fixed" | "percent";

export interface FormatOption {
  id: NumberStyle;
  label: string;
  needsDecimals: boolean;
}

export const NUMBER_STYLES: FormatOption[] = [
  { id: "plain", label: "原始文本", needsDecimals: false },
  { id: "thousands", label: "千分位", needsDecimals: false },
  { id: "fixed", label: "固定小数位", needsDecimals: true },
  { id: "percent", label: "百分比", needsDecimals: true },
];

export interface NumberRule {
  column: string;
  style: NumberStyle;
  decimals: number;
}

export function styleOption(id: string): FormatOption | null {
  return NUMBER_STYLES.find((entry) => entry.id === id) ?? null;
}

/** A cell value as a number, or null when it is not one (blank included). */
export function parseNumber(text: string): number | null {
  const trimmed = text.trim().replace(/,/g, "");
  if (trimmed === "") return null;
  const parsed = Number(trimmed);
  return Number.isFinite(parsed) ? parsed : null;
}

function withGrouping(value: number, decimals: number): string {
  const fixed = value.toFixed(decimals);
  const [whole, fraction] = fixed.split(".");
  const grouped = whole.replace(/\B(?=(\d{3})+(?!\d))/g, ",");
  return fraction === undefined ? grouped : `${grouped}.${fraction}`;
}

/** Display text for one cell under one column rule; non-numbers stay untouched. */
export function formatValue(text: string, rule: NumberRule | undefined): string {
  if (!rule || rule.style === "plain") return text;
  const value = parseNumber(text);
  if (value === null) return text;
  const decimals = Math.max(0, Math.min(6, Math.trunc(rule.decimals)));
  if (rule.style === "thousands") return withGrouping(value, 0);
  if (rule.style === "fixed") return withGrouping(value, decimals);
  return `${(value * 100).toFixed(decimals)}%`;
}

/** Rule lookup by column; one rule per column keeps the dialog simple. */
export function ruleFor(rules: NumberRule[], column: string): NumberRule | undefined {
  return rules.find((rule) => rule.column === column);
}

export function setRule(rules: NumberRule[], rule: NumberRule): NumberRule[] {
  const rest = rules.filter((entry) => entry.column !== rule.column);
  return rule.style === "plain"
    ? rest
    : [...rest, rule];
}
