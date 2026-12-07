// Rectangle selection arithmetic and the transaction ops it produces. The
// backend validates every op (row 1-based, column name); this file only builds
// the list and refuses to build one that is too large for one request.

export interface Cell {
  row: number;
  col: number;
}

export interface Bounds {
  top: number;
  left: number;
  bottom: number;
  right: number;
}

export const MAX_CELLS_PER_WRITE = 200;

export function boundsOf(anchor: Cell, focus: Cell): Bounds {
  return {
    top: Math.min(anchor.row, focus.row),
    bottom: Math.max(anchor.row, focus.row),
    left: Math.min(anchor.col, focus.col),
    right: Math.max(anchor.col, focus.col),
  };
}

export function cellCount(anchor: Cell, focus: Cell): number {
  const bounds = boundsOf(anchor, focus);
  return (bounds.bottom - bounds.top + 1) * (bounds.right - bounds.left + 1);
}

/** All cells in the rectangle, row-major, capped by `maxCells`. */
export function cellsInRange(
  anchor: Cell,
  focus: Cell,
  maxCells = MAX_CELLS_PER_WRITE,
): Cell[] {
  const bounds = boundsOf(anchor, focus);
  const cells: Cell[] = [];
  for (let row = bounds.top; row <= bounds.bottom; row += 1) {
    for (let col = bounds.left; col <= bounds.right; col += 1) {
      if (cells.length >= maxCells) return cells;
      cells.push({ row, col });
    }
  }
  return cells;
}

/**
 * One `set:` op per cell, joined the way `/edit?action=transaction` expects.
 * `columns[cell.col]` resolves the header name; unknown columns are skipped so
 * a stale schema cannot produce a batch the backend rejects wholesale.
 */
/**
 * The transaction text for "put this value in every cell of the range".
 *
 * `null` when the value cannot be written at all. The grammar joins operations with `;`, so
 * a value containing one would silently become two operations — `set:1:amount:a` followed by
 * the fragment `b` — and the user would be told something was written that they never asked
 * for. Refusing is the only safe answer; the caller shows why.
 */
export function rangeOps(cells: Cell[], columns: string[], value: string): string | null {
  if (value.includes(";") || value.includes("\n") || value.includes("\r")) return null;
  const ops: string[] = [];
  for (const cell of cells) {
    const column = columns[cell.col];
    if (!column) continue;
    ops.push(`set:${cell.row + 1}:${column}:${value}`);
  }
  return ops.length === 0 ? null : ops.join(";");
}
