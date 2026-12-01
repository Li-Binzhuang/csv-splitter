// The conditional-format rule list as one readable table: every stored rule gets
// a plain-language line ("amount 不小于 1000 · 红"), and deleting a row deletes
// exactly that rule from the sheet's stored list.

import { RULE_COLORS, RULE_OPS, type FormatRule } from "./conditional.ts";

export const RULES_KEY = "csvx.rules.v1";

/** A rule as the manager shows it: one row, no syntax. */
export interface RuleRow {
  id: string;
  column: string;
  /** "不小于"/"包含"/"为空" — words, not operator glyphs. */
  condition: string;
  value: string;
  /** Colour name ("红") plus the swatch to paint. */
  colorName: string;
  color: string;
  /** "amount 不小于 1000 · 红" for a title/tooltip. */
  summary: string;
}

/** Storage payload: one rule list per sheet path. */
export type RuleStore = Record<string, FormatRule[]>;

function colorName(value: string): string {
  return RULE_COLORS.find((entry) => entry.value === value)?.label ?? "自定义";
}

function conditionWords(rule: FormatRule): { condition: string; value: string } {
  const option = RULE_OPS.find((entry) => entry.token === rule.op);
  if (!option) return { condition: "未知条件", value: rule.value };
  if (!option.needsValue) return { condition: option.label, value: "" };
  return { condition: option.label, value: rule.value };
}

export function ruleRow(rule: FormatRule): RuleRow {
  const words = conditionWords(rule);
  const name = colorName(rule.color);
  const summary =
    words.value === ""
      ? `${rule.column} ${words.condition} · ${name}`
      : `${rule.column} ${words.condition} ${words.value} · ${name}`;
  return {
    id: rule.id,
    column: rule.column,
    condition: words.condition,
    value: words.value,
    colorName: name,
    color: rule.color,
    summary,
  };
}

export function ruleRows(rules: readonly FormatRule[]): RuleRow[] {
  return rules.map(ruleRow);
}

/** "3 条规则 · 覆盖 2 列". */
export function rulesSummary(rules: readonly FormatRule[]): string {
  if (rules.length === 0) return "还没有条件格式规则";
  const columns = new Set(rules.map((rule) => rule.column));
  return `${rules.length} 条规则 · 覆盖 ${columns.size} 列`;
}

/** Delete one rule by id; the rest keep their order. */
export function dropRule(rules: readonly FormatRule[], id: string): FormatRule[] {
  return rules.filter((rule) => rule.id !== id);
}

/** Parse the whole store defensively: unknown shapes never throw. */
export function parseRuleStore(raw: string | null): RuleStore {
  if (!raw) return {};
  try {
    const value: unknown = JSON.parse(raw);
    if (!value || typeof value !== "object" || Array.isArray(value)) return {};
    const store: RuleStore = {};
    for (const [path, list] of Object.entries(value as Record<string, unknown>)) {
      if (!Array.isArray(list)) continue;
      const rules: FormatRule[] = [];
      for (const item of list) {
        const rule = parseRule(item);
        if (rule) rules.push(rule);
      }
      if (rules.length > 0) store[path] = rules;
    }
    return store;
  } catch {
    return {};
  }
}

function parseRule(value: unknown): FormatRule | null {
  if (!value || typeof value !== "object") return null;
  const rule = value as Record<string, unknown>;
  const column = typeof rule.column === "string" ? rule.column : "";
  const op = typeof rule.op === "string" ? rule.op : "";
  const color = typeof rule.color === "string" ? rule.color : "";
  const id = typeof rule.id === "string" ? rule.id : "";
  const ruleValue = typeof rule.value === "string" ? rule.value : "";
  if (column === "" || id === "" || !RULE_OPS.some((entry) => entry.token === op)) return null;
  return { id, column, op: op as FormatRule["op"], value: ruleValue, color: color || RULE_COLORS[0].value };
}

/** Rules stored for one sheet. */
export function rulesFor(store: RuleStore, path: string): FormatRule[] {
  return store[path] ?? [];
}

/** Replace one sheet's rules, dropping the sheet when the list becomes empty. */
export function withRules(store: RuleStore, path: string, rules: readonly FormatRule[]): RuleStore {
  const next: RuleStore = { ...store };
  if (rules.length === 0) delete next[path];
  else next[path] = [...rules];
  return next;
}

export function loadRuleStore(): RuleStore {
  try {
    return parseRuleStore(globalThis.localStorage?.getItem(RULES_KEY) ?? null);
  } catch {
    return {};
  }
}

export function saveRuleStore(store: RuleStore): void {
  try {
    globalThis.localStorage?.setItem(RULES_KEY, JSON.stringify(store));
  } catch {
    // A blocked/full storage must not break the grid.
  }
}
