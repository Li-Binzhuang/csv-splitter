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
  | "end";

export function moveFor(key: string, shift = false): Move | null {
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
      return "home";
    case "End":
      return "end";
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
  }
  return { row, col };
}
