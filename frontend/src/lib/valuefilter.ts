// Value multi-select filtering: pick values from a column's own list and the app
// builds one `col in a,b,c` clause (the backend matches the list case-insensitively),
// so the user never types a value or a separator.

import { describeValueList } from "./filterchips.ts";

export interface ValueOption {
  value: string;
  count: number;
}

/** Values listed in the dialog; one clause carries at most VALUE_LIMIT. */
export const VALUE_OPTIONS = 20;
export const VALUE_LIMIT = 30;

/** `/groupby` rows ([value, count]) → options, skipping empty values. */
export function valueOptions(rows: readonly (readonly (string | number)[])[]): ValueOption[] {
  const options: ValueOption[] = [];
  for (const row of rows) {
    const value = String(row[0] ?? "");
    const count = Number(row[1] ?? 0);
    if (value.trim() === "") continue;
    options.push({ value, count: Number.isFinite(count) ? count : 0 });
    if (options.length >= VALUE_OPTIONS) break;
  }
  return options;
}

export function toggleValue(selected: readonly string[], value: string): string[] {
  return selected.includes(value)
    ? selected.filter((entry) => entry !== value)
    : [...selected, value];
}

export function selectAllValues(options: readonly ValueOption[], limit = VALUE_LIMIT): string[] {
  return options.slice(0, limit).map((option) => option.value);
}

/** Values that cannot travel inside a comma list; they are named, not dropped silently. */
export function unskippableValues(values: readonly string[]): string[] {
  return values.filter((value) => value.includes(",") || value.includes("|"));
}

export interface ValueClause {
  /** One clause per filter group; empty when nothing was selected. */
  clauses: string[];
  /** Selected values that cannot be expressed in a list clause. */
  skipped: string[];
}

/**
 * Build the filter for a set of values: a single `col in a,b,c` clause, and a
 * separate `col empty` when the empty value was picked.
 */
export function buildValueFilter(column: string, values: readonly string[]): ValueClause {
  const name = column.trim();
  if (!name) return { clauses: [], skipped: [] };
  const skipped = unskippableValues(values);
  const usable = values.filter((value) => !skipped.includes(value)).slice(0, VALUE_LIMIT);
  const clauses: string[] = [];
  if (usable.includes("")) clauses.push(`${name} empty`);
  const plain = usable.filter((value) => value !== "");
  if (plain.length > 0) clauses.push(`${name} in ${plain.join(",")}`);
  return { clauses, skipped };
}

/** "city 属于 Puebla、CDMX 等 3 个值" — the dialog's preview line. */
/** Where the listed values came from: exact group counts or a sampled fallback. */
export interface ValueSource {
  options: ValueOption[];
  /** True when the list came from a sample (very high-cardinality columns). */
  sampled: boolean;
  /** Rows the sample covered, for the label. */
  sampledRows?: number;
}

export function valueSourceLabel(source: ValueSource, options = VALUE_OPTIONS): string {
  if (source.options.length === 0) return "这一列没有可选值，直接用上面的条件";
  if (source.sampled) {
    return `按 ${(source.sampledRows ?? 0).toLocaleString()} 行样本取的前 ${source.options.length} 个值`;
  }
  return `前 ${Math.min(source.options.length, options)} 个取值`;
}

/** Pick the sampled top values for one column out of a /stats answer. */
export function sampledValueSource(
  columns: readonly { name: string; top: [string, number][]; sampled: number }[],
  column: string,
): ValueSource {
  const entry = columns.find((item) => item.name === column);
  if (!entry) return { options: [], sampled: true, sampledRows: 0 };
  return {
    options: valueOptions(entry.top),
    sampled: true,
    sampledRows: entry.sampled,
  };
}

export function valuePreview(column: string, values: readonly string[]): string {
  if (values.length === 0) return "还没有选值";
  return describeValueList(column, values);
}

export function valuePickLabel(values: readonly string[]): string {
  return values.length === 0 ? "按选中值筛选" : `按选中值筛选（${values.length}）`;
}
