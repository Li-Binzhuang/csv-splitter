// Insert/delete row operations: 1-based wire rows, built from the selected
// 0-based row. A blank insert carries no cells; the sheet pads it on read.

export function insertAboveOp(row: number): string {
  return `insert:${Math.max(0, row) + 1}:`;
}

export function insertBelowOp(row: number): string {
  return `insert:${Math.max(0, row) + 2}:`;
}

export function deleteRowOp(row: number, count = 1): string {
  return `delete:${Math.max(0, row) + 1}:${Math.max(1, Math.floor(count))}`;
}

export function rowOpsLabel(kind: "above" | "below" | "delete", row: number): string {
  const shown = Math.max(0, row) + 1;
  if (kind === "above") return `insert a blank row above row ${shown}`;
  if (kind === "below") return `insert a blank row below row ${shown}`;
  return `delete row ${shown}`;
}
