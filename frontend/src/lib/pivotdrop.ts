// One drag-and-drop decision for the pivot builder: which field goes into rows,
// the column axis, or values (with the currently chosen aggregate).

import { addRowField, addValue, type AggOp, type ValueField } from "./pivotbuild.ts";

export type PivotZone = "rows" | "columns" | "values";

export interface PivotDraft {
  rows: string[];
  cols: string;
  values: ValueField[];
}

export function dropField(
  draft: PivotDraft,
  zone: PivotZone,
  column: string,
  op: AggOp,
): PivotDraft {
  if (!column) return draft;
  if (zone === "rows") {
    return { ...draft, rows: addRowField(draft.rows, column) };
  }
  if (zone === "columns") {
    return { ...draft, cols: column };
  }
  return { ...draft, values: addValue(draft.values, column, op) };
}

export function dropLabel(zone: PivotZone, column: string): string {
  if (zone === "rows") return `按 ${column} 分行`;
  if (zone === "columns") return `按 ${column} 展开列`;
  return `汇总 ${column}`;
}
