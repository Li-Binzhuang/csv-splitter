// Keyboard movement over a virtual grid. The backend never moves a cursor, so
// this stays a pure function of the current cell and the sheet's shape.

export interface Cell {
  row: number;
  col: number;
}

export type Move =
  | "up"
  | "down"
  | "left"
  | "right"
  | "tab"
  | "backtab"
  | "home"
  | "end"
  | "first"
  | "last"
  | "pageup"
  | "pagedown";

export function moveFor(key: string, shift = false, ctrl = false): Move | null {
  switch (key) {
    case "ArrowUp":
      return "up";
    case "ArrowDown":
      return "down";
    case "ArrowLeft":
      return "left";
    case "ArrowRight":
      return "right";
    case "Tab":
      return shift ? "backtab" : "tab";
    case "Home":
      // Ctrl+Home is "first row"; plain Home is "first column of this row" (Excel).
      return ctrl ? "first" : "home";
    case "End":
      return ctrl ? "last" : "end";
    case "PageUp":
      return "pageup";
    case "PageDown":
      return "pagedown";
    default:
      return null;
  }
}

/** Next cell after `move`, clamped to the grid (never leaves the sheet). */
export function nextCell(
  cell: Cell,
  move: Move,
  rowCount: number,
  colCount: number,
  pageRows = 20,
): Cell {
  if (rowCount <= 0 || colCount <= 0) return cell;
  const maxRow = rowCount - 1;
  const maxCol = colCount - 1;
  let row = cell.row;
  let col = cell.col;
  switch (move) {
    case "up":
      row = Math.max(0, row - 1);
      break;
    case "down":
      row = Math.min(maxRow, row + 1);
      break;
    case "left":
      col = Math.max(0, col - 1);
      break;
    case "right":
      col = Math.min(maxCol, col + 1);
      break;
    case "tab":
      if (col < maxCol) col += 1;
      else if (row < maxRow) {
        row += 1;
        col = 0;
      }
      break;
    case "backtab":
      if (col > 0) col -= 1;
      else if (row > 0) {
        row -= 1;
        col = maxCol;
      }
      break;
    case "home":
      col = 0;
      break;
    case "end":
      col = maxCol;
      break;
    case "first":
      row = 0;
      break;
    case "last":
      row = maxRow;
      break;
    case "pageup":
      row = Math.max(0, row - Math.max(1, pageRows));
      break;
    case "pagedown":
      row = Math.min(maxRow, row + Math.max(1, pageRows));
      break;
  }
  return { row, col };
}

/**
 * Tab is Excel's "next cell", but it must not become a keyboard trap: once it cannot
 * move the cursor (last cell / first cell), the browser has to take focus out of the
 * sheet instead of swallowing the key forever.
 */
export function tabExitsGrid(move: Move, from: Cell, to: Cell): boolean {
  if (move !== "tab" && move !== "backtab") return false;
  return from.row === to.row && from.col === to.col;
}

/** Keys that should put the cursor on the grid when nothing is selected yet. */
export function startsSelection(key: string): boolean {
  return [
    "ArrowUp",
    "ArrowDown",
    "ArrowLeft",
    "ArrowRight",
    "PageUp",
    "PageDown",
    "Home",
    "End",
  ].includes(key);
}

/** True when the key event came from a field that owns its own keys. */
export function ownsKeys(target: { tagName?: string; isContentEditable?: boolean } | null): boolean {
  if (!target) return false;
  if (target.isContentEditable) return true;
  return ["INPUT", "TEXTAREA", "SELECT"].includes((target.tagName ?? "").toUpperCase());
}

/** Keys that open the cell editor on the selected cell (Excel: Enter and F2). */
export function opensEditor(key: string): boolean {
  return key === "Enter" || key === "F2";
}

/**
 * The scrollLeft that brings a column into view: move as little as possible, never
 * jump when the column is already visible.
 */
export function nextScrollLeft(
  scrollLeft: number,
  viewport: number,
  left: number,
  width: number,
): number {
  if (viewport <= 0) return scrollLeft;
  if (left < scrollLeft) return Math.max(0, left);
  if (left + width > scrollLeft + viewport) return Math.max(0, left + width - viewport);
  return scrollLeft;
}
