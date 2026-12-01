// Where the keyboard focus indicator lives. The sheet is a single focusable scroll
// box, but the user's "I am here" is the cursor cell: drawing the browser's own
// outline around the box *and* the ring on the cell puts two answers on one
// question, and the outer one says nothing about which cell is active. One pure
// decision feeds the DOM attribute, the CSS and the active-cell id, so the ring and
// the cursor cannot drift apart.

export type FocusIndicator = "cell" | "wrap" | "none";

export interface CursorCell {
  row: number;
  col: number;
}

export interface FocusState {
  /** Does the scroll box itself own the keyboard focus right now? */
  focused: boolean;
  /** An open cell editor owns the focus instead of the box. */
  editing: boolean;
  selection: CursorCell | null;
  /** The rows actually painted (from inclusive, to exclusive). */
  rendered: { from: number; to: number };
  columns: number;
  /** Id scope, so two sheets on one page (the compare strip) never share cell ids. */
  scope?: string;
}

/** Is the cursor cell actually in the DOM? A ring cannot point at a missing cell. */
export function cellRendered(state: FocusState): boolean {
  const cell = state.selection;
  if (!cell) return false;
  if (cell.col < 0 || cell.col >= state.columns) return false;
  if (cell.row < 0) return false;
  return cell.row >= state.rendered.from && cell.row < state.rendered.to;
}

/**
 * Which element carries the focus indication:
 *  - "cell": the box has focus and there is a painted cursor cell → ring on the cell;
 *  - "wrap": the box has focus but nothing to point at → ring on the box, so the
 *    keyboard user still sees where focus landed;
 *  - "none": the box does not own focus, or the editor does.
 */
export function focusIndicator(state: FocusState): FocusIndicator {
  if (!state.focused) return "none";
  if (state.editing) return "none";
  return cellRendered(state) ? "cell" : "wrap";
}

/**
 * The row the cursor starts on when the sheet has no cursor yet. It has to be a row the
 * user can actually see: starting at row 0 while scrolled to row 164 puts the ring on an
 * off-screen cell, and the user is told the sheet has focus but not where.
 */
export function firstVisibleRow(scrollTop: number, rowHeight: number, total: number): number {
  if (total <= 0) return 0;
  const height = rowHeight > 0 ? rowHeight : 1;
  const row = Math.floor(Math.max(0, scrollTop) / height);
  return Math.min(total - 1, Math.max(0, row));
}

/** Stable DOM id for a cell, so the ring's identity has a single source. */
export function cellDomId(row: number, col: number, scope = "cell"): string {
  return `${scope}-r${row}-c${col}`;
}

/** The id of the cell that carries the ring, or null when the box carries it. */
export function activeCellId(state: FocusState): string | null {
  if (focusIndicator(state) !== "cell" || !state.selection) return null;
  return cellDomId(state.selection.row, state.selection.col, state.scope);
}

