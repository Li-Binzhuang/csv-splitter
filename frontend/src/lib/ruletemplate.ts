// Named conditional-format rule sets, per sheet. Applying a template remaps all
// of its rules onto the target column so the same look can be reused elsewhere.

import type { FormatRule } from "./conditional.ts";

export const RULE_TEMPLATES_V1 = "csvx.ruletemplates.v1";

export interface RuleTemplate {
  name: string;
  path: string;
  rules: FormatRule[];
}

export type RuleTemplateMap = Record<string, RuleTemplate>;

export function parseRuleTemplates(raw: string | null): RuleTemplateMap {
  if (!raw) return {};
  try {
    const value: unknown = JSON.parse(raw);
    if (typeof value !== "object" || value === null) return {};
    const out: RuleTemplateMap = {};
    for (const [key, entry] of Object.entries(value)) {
      if (typeof entry !== "object" || entry === null) continue;
      const item = entry as Record<string, unknown>;
      const rules = Array.isArray(item.rules) ? item.rules.filter(isRule) : [];
      out[key] = {
        name: typeof item.name === "string" ? item.name : key,
        path: typeof item.path === "string" ? item.path : "",
        rules,
      };
    }
    return out;
  } catch {
    return {};
  }
}

function isRule(entry: unknown): entry is FormatRule {
  if (typeof entry !== "object" || entry === null) return false;
  const rule = entry as Record<string, unknown>;
  return (
    typeof rule.id === "string" &&
    typeof rule.column === "string" &&
    typeof rule.op === "string" &&
    typeof rule.value === "string" &&
    typeof rule.color === "string"
  );
}

export function saveRuleTemplate(
  map: RuleTemplateMap,
  template: RuleTemplate,
): RuleTemplateMap {
  return { ...map, [template.name]: template };
}

export function removeRuleTemplate(map: RuleTemplateMap, name: string): RuleTemplateMap {
  const next = { ...map };
  delete next[name];
  return next;
}

export function ruleTemplatesFor(map: RuleTemplateMap, path: string): RuleTemplate[] {
  return Object.values(map)
    .filter((template) => template.path === path)
    .sort((a, b) => a.name.localeCompare(b.name));
}

/** Replace that column's rules with the template's, preserving all other columns. */
export function applyRuleTemplate(
  rules: FormatRule[],
  template: RuleTemplate,
  target: string,
): FormatRule[] {
  const kept = rules.filter((rule) => rule.column !== target);
  const added = template.rules.map((rule, index) => ({
    ...rule,
    id: `${target}:tpl:${index}`,
    column: target,
  }));
  return [...kept, ...added];
}

export function ruleTemplateSummary(template: RuleTemplate): string {
  return `${template.rules.length} 条规则`;
}
