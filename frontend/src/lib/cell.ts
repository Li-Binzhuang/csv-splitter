// `/cell` answers one cell by name: the backend's value, the row key and the
// sheet total. The drawer only labels those fields.

import type { CellResponse } from "./api";

export function displayValue(cell: CellResponse): string {
  return cell.value === "" ? "（空）" : cell.value;
}

/** Internal row key → plain words ("原生第 12 行"); anything else unchanged. */
export function keyLabel(key: string): string {
  if (key.startsWith("b:")) return `原生第 ${key.slice(2)} 行`;
  if (key.startsWith("v:")) return `插入第 ${key.slice(2)} 行`;
  return key === "" ? "（未命名行）" : key;
}

/** "第 12 行 / 共 6003 行" — the row is 1-based, exactly as the API requires. */
export function positionLabel(cell: CellResponse): string {
  return `第 ${cell.row} 行 / 共 ${cell.total.toLocaleString()} 行`;
}

export function describeCell(cell: CellResponse): string {
  return `${cell.column} · ${positionLabel(cell)} · ${keyLabel(cell.key)}`;
}
