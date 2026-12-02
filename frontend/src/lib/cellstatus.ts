// Selected-cell status line: address, displayed value and effective type.
// Three fields, all derived from the grid's current selection and row cache.

import { kindLabel } from "./coltype.ts";
import { cellAddress } from "./grid.ts";

export interface CellStatus {
  address: string;
  value: string;
  type: string;
}

export function cellStatus(row: number, col: number, value: string, type: string): CellStatus {
  return {
    address: cellAddress(row, col),
    value: value === "" ? "（空）" : value,
    // The status line is read in a Chinese interface; "number" there was the last
    // leftover of the backend's vocabulary.
    type: kindLabel(type) || "文本列",
  };
}

export function statusFields(status: CellStatus): string[] {
  return [status.address, status.value, status.type];
}

export function statusLine(status: CellStatus | null): string {
  if (!status) return "未选择单元格";
  return `${status.address} · ${status.value} · ${status.type}`;
}
