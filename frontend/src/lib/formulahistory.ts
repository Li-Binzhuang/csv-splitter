// Recent formulas per sheet: a successful evaluation is worth reusing. The list
// is capped, de-duplicated and kept in the browser only.

export const FORMULA_HISTORY_KEY = "csvx.formulahistory.v1";
export const FORMULA_LIMIT = 5;

export interface FormulaHistoryMap {
  [path: string]: string[];
}

export function cleanFormula(text: string): string {
  return text.trim().replace(/\s+/g, " ");
}

export function pushFormula(history: readonly string[], formula: string, limit = FORMULA_LIMIT): string[] {
  const text = cleanFormula(formula);
  if (text === "" || !text.startsWith("=")) return [...history];
  const rest = history.filter((entry) => cleanFormula(entry) !== text);
  return [text, ...rest].slice(0, Math.max(1, limit));
}

export function historyLabel(formula: string): string {
  const text = cleanFormula(formula);
  return text.length <= 48 ? text : `${text.slice(0, 45)}…`;
}

export function loadFormulaHistory(): FormulaHistoryMap {
  try {
    const raw = globalThis.localStorage?.getItem(FORMULA_HISTORY_KEY);
    if (!raw) return {};
    const parsed: unknown = JSON.parse(raw);
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return {};
    const map: FormulaHistoryMap = {};
    for (const [path, list] of Object.entries(parsed as Record<string, unknown>)) {
      if (!Array.isArray(list)) continue;
      const entries: string[] = [];
      for (const item of list) {
        if (typeof item === "string" && item.trim().startsWith("=")) entries.push(cleanFormula(item));
      }
      map[path] = entries.slice(0, FORMULA_LIMIT);
    }
    return map;
  } catch {
    return {};
  }
}

export function saveFormulaHistory(map: FormulaHistoryMap): void {
  try {
    globalThis.localStorage?.setItem(FORMULA_HISTORY_KEY, JSON.stringify(map));
  } catch {
    // Blocked storage must not break the formula bar.
  }
}
