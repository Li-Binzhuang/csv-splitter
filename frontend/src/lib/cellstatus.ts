// Selected-cell status line: address, displayed value and effective type.
// Three fields, all derived from the grid's current selection and row cache.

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
    type: type || "text",
  };
}

export function statusFields(status: CellStatus): string[] {
  return [status.address, status.value, status.type];
}

export function statusLine(status: CellStatus | null): string {
  if (!status) return "未选择单元格";
  return `${status.address} · ${status.value} · ${status.type}`;
}
