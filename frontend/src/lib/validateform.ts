// Visual validation: pick a column and a rule from dropdowns; the dialog builds
// the same `column:rule` / `column>=value` strings `/validate` already parses.

export interface RuleOption {
  id: string;
  label: string;
  needsValue: boolean;
}

export const RULES: RuleOption[] = [
  { id: "not-empty", label: "不能为空", needsValue: false },
  { id: "numeric", label: "必须是数字", needsValue: false },
  { id: "int", label: "必须是整数", needsValue: false },
  { id: "date", label: "必须是日期", needsValue: false },
  { id: "unique", label: "必须唯一", needsValue: false },
  { id: ">=", label: "≥", needsValue: true },
  { id: ">", label: ">", needsValue: true },
  { id: "<=", label: "≤", needsValue: true },
  { id: "<", label: "<", needsValue: true },
  { id: "=", label: "=", needsValue: true },
];

export function buildCheck(column: string, rule: string, value = ""): string | null {
  const name = column.trim();
  const option = RULES.find((entry) => entry.id === rule);
  if (!name || !option) return null;
  if (!option.needsValue) return `${name}:${rule}`;
  const text = value.trim();
  if (!text) return null;
  return `${name}${rule}${text}`;
}

/** Rules survive as chips; duplicates are not added twice. */
export function addCheck(checks: string[], next: string): string[] {
  return checks.includes(next) ? checks : [...checks, next];
}

export function removeCheck(checks: string[], drop: string): string[] {
  return checks.filter((check) => check !== drop);
}

export function checksText(checks: string[]): string {
  return checks.join(";");
}

/** "minRows=100 · maxEmpty=0 · unique=id,cust_no" — the gate dialog's preview. */
export function gateBrief(minRows: string, maxEmpty: string, unique: string[]): string {
  const parts = [
    minRows === "" ? "minRows=—" : `minRows=${minRows}`,
    maxEmpty === "" ? "maxEmpty=—" : `maxEmpty=${maxEmpty}`,
    unique.length === 0 ? "unique=—" : `unique=${unique.join(",")}`,
  ];
  return parts.join(" · ");
}
