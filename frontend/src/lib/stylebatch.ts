// "Make every numeric column look like this one": a batch writes the same
// presentation style to the sibling columns of one kind. Still display only.

import { setStyle, type ColumnStyle, type StyleStore } from "./columnstyle.ts";

export type StyleTarget = "numeric" | "text";

export function isNumericKind(kind: string): boolean {
  const value = kind.toLowerCase();
  return value === "number" || value === "numeric" || value === "integer" || value === "float";
}

export function targetColumns(
  columns: readonly string[],
  kinds: Readonly<Record<string, string>>,
  target: StyleTarget,
): string[] {
  return columns.filter((column) => {
    const kind = (kinds[column] ?? "text").toLowerCase();
    return target === "numeric" ? isNumericKind(kind) : kind === "text";
  });
}

export function applyStyleBatch(
  store: StyleStore,
  path: string,
  columns: readonly string[],
  style: ColumnStyle,
): StyleStore {
  return columns.reduce((next, column) => setStyle(next, path, column, style), store);
}

export function batchLabel(target: StyleTarget, count: number): string {
  return `套用到 ${count} 个${target === "numeric" ? "数值" : "文本"}列`;
}
