// Pivot without an expression: pick row fields, an optional column field and
// value fields with an aggregate from a dropdown. The dialog composes exactly the
// `rows` / `cols` / `values` strings `/pivot` already expects.

export const AGG_OPS = ["sum", "count", "mean", "min", "max"] as const;
export type AggOp = (typeof AGG_OPS)[number];

export interface ValueField {
  column: string;
  op: AggOp;
}

export function aggSpec(values: ValueField[]): string {
  return values
    .filter((value) => value.column.trim() !== "")
    .map((value) => `${value.column}:${value.op}`)
    .join(",");
}

/** "行：city·amount · 值：求和(amount)" — the dialog's one-line summary. */
export function pivotBrief(rows: string[], cols: string, values: ValueField[]): string {
  const parts = [`行：${rows.length > 0 ? rows.join("、") : "—"}`];
  if (cols) parts.push(`列：${cols}`);
  const shown = values
    .filter((value) => value.column.trim() !== "")
    .map((value) => `${aggOpLabel(value.op)}(${value.column})`);
  parts.push(`值：${shown.length > 0 ? shown.join("，") : "—"}`);
  return parts.join(" · ");
}

/** A value field defaults to sum; count is the only op that needs no numbers. */
export function addValue(values: ValueField[], column: string, op: AggOp = "sum"): ValueField[] {
  if (values.some((value) => value.column === column)) {
    return values.map((value) => (value.column === column ? { column, op } : value));
  }
  return [...values, { column, op }];
}

export function removeValue(values: ValueField[], column: string): ValueField[] {
  return values.filter((value) => value.column !== column);
}

/** Row/column role assignment: a column belongs to at most one axis list. */
export function addRowField(rows: string[], column: string): string[] {
  return rows.includes(column) ? rows : [...rows, column];
}

export function removeRowField(rows: string[], column: string): string[] {
  return rows.filter((entry) => entry !== column);
}

/** `sum`/`count`/… are what the backend understands; these are what a person reads. */
export function aggOpLabel(op: AggOp): string {
  switch (op) {
    case "sum":
      return "求和";
    case "count":
      return "计数";
    case "mean":
      return "平均";
    case "min":
      return "最小值";
    case "max":
      return "最大值";
  }
}
