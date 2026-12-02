// Function wizard: the user picks a formula shape and fills column/number slots.
// The text it produces is the grammar documented in docs (column refs, no `=`), and
// the backend evaluates it per row; nothing is computed in the browser.

export type Slot = "column" | "number";

export interface FormulaShape {
  id: string;
  label: string;
  group: "aggregate" | "math" | "text" | "date" | "logic";
  /** Formula template with `{0}`, `{1}` … placeholders. */
  template: string;
  slots: Slot[];
}

export const SHAPES: FormulaShape[] = [
  { id: "sum", label: "整列合计 sum(col)", group: "aggregate", template: "sum({0})", slots: ["column"] },
  { id: "average", label: "整列平均 average(col)", group: "aggregate", template: "average({0})", slots: ["column"] },
  { id: "count", label: "整列计数 count(col)", group: "aggregate", template: "count({0})", slots: ["column"] },
  { id: "multiply", label: "两列相乘 a * b", group: "math", template: "{0} * {1}", slots: ["column", "column"] },
  { id: "plus", label: "两列相加 a + b", group: "math", template: "{0} + {1}", slots: ["column", "column"] },
  { id: "round", label: "四舍五入 round(x, n)", group: "math", template: "round({0}, {1})", slots: ["column", "number"] },
  { id: "concat", label: "拼接两列 concat(a, b)", group: "text", template: "concat({0}, {1})", slots: ["column", "column"] },
  { id: "upper", label: "转大写 upper(col)", group: "text", template: "upper({0})", slots: ["column"] },
  { id: "len", label: "文本长度 len(col)", group: "text", template: "len({0})", slots: ["column"] },
  { id: "year", label: "取年份 year(col)", group: "date", template: "year({0})", slots: ["column"] },
  { id: "month", label: "取月份 month(col)", group: "date", template: "month({0})", slots: ["column"] },
  { id: "iferror", label: "出错时用替代值 iferror(x, fallback)", group: "logic", template: "iferror({0}, {1})", slots: ["column", "number"] },
];

/** Name lookup that also tolerates an unknown id (returns null). */
export function shapeById(id: string): FormulaShape | null {
  return SHAPES.find((shape) => shape.id === id) ?? null;
}

/** Bracket a column name that would not parse bare (spaces or trailing digits). */
export function columnRef(name: string): string {
  const text = name.trim();
  if (text === "") return "";
  if (!/^[A-Za-z_][A-Za-z0-9_$]*$/.test(text) || /^[A-Za-z]+\d+$/.test(text)) {
    return `[${text}]`;
  }
  return text;
}

/** "a * b" with real column refs, or null while a slot is still empty. */
export function buildFormula(shapeId: string, args: string[]): string | null {
  const shape = shapeById(shapeId);
  if (!shape) return null;
  const filled: string[] = [];
  for (let index = 0; index < shape.slots.length; index += 1) {
    const raw = (args[index] ?? "").trim();
    if (raw === "") return null;
    filled.push(shape.slots[index] === "column" ? columnRef(raw) : raw);
  }
  return shape.template.replace(/\{(\d)\}/g, (_, slot: string) => filled[Number(slot)] ?? "");
}

/** A new column needs a header name; keep it to what a CSV header allows. */
export function validColumnName(name: string): boolean {
  return /^[A-Za-z_][A-Za-z0-9_ ]*$/.test(name.trim()) && name.trim().length <= 40;
}

/** The category in Chinese; `aggregate`/`math`/… are internal ids, not labels. */
export function wizardGroupLabel(group: FormulaShape["group"]): string {
  switch (group) {
    case "aggregate":
      return "聚合";
    case "math":
      return "数学";
    case "text":
      return "文本";
    case "date":
      return "日期";
    case "logic":
      return "逻辑";
  }
}
