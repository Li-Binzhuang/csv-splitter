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

/** Human label for a wire check: `name · 不能为空`, `amount · ≥ 0`. */
export function describeCheck(check: string): string {
  const symbolic = check.split(":").length === 2 && !check.includes(">") && !check.includes("<") && !check.includes("=");
  if (check.includes(":")) {
    const [column, rule] = check.split(":");
    const option = RULES.find((entry) => entry.id === rule);
    if (option && !option.needsValue) return `${column} · ${option.label}`;
  }
  if (symbolic) {
    const option = RULES.find((entry) => entry.id === check.split(":")[1]);
    if (option) return `${check.split(":")[0]} · ${option.label}`;
  }
  const op = RULES.filter((entry) => entry.needsValue)
    .map((entry) => entry.id)
    .find((id) => check.includes(id));
  if (op) {
    const at = check.indexOf(op);
    const value = check.slice(at + op.length).trim();
    const option = RULES.find((entry) => entry.id === op);
    return `${check.slice(0, at).trim()} · ${option?.label ?? op} ${value}`.trim();
  }
  return check;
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
