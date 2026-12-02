// The side drawer has one width for seven different panels: a stats table wants room, a
// report preview wants a page, and neither should be guessed for the user. Dragging the
// edge sets it once and the choice sticks.

export const DRAWER_MIN = 280;
export const DRAWER_MAX = 900;
export const DRAWER_DEFAULT = 380;

const KEY = "csvx.drawerwidth.v1";

/** Keeps a width inside the range where the grid still shows a usable column or two. */
export function clampDrawerWidth(width: number): number {
  if (!Number.isFinite(width)) return DRAWER_DEFAULT;
  return Math.min(DRAWER_MAX, Math.max(DRAWER_MIN, Math.round(width)));
}

/**
 * Dragging the left edge right shrinks the drawer: the handle sits on the drawer's left,
 * so the pointer's horizontal movement is subtracted.
 */
export function resizeFromDrag(startWidth: number, deltaX: number): number {
  return clampDrawerWidth(startWidth - deltaX);
}

export function loadDrawerWidth(): number {
  try {
    const raw = globalThis.localStorage?.getItem(KEY);
    const parsed = raw ? Number(raw) : NaN;
    return Number.isFinite(parsed) ? clampDrawerWidth(parsed) : DRAWER_DEFAULT;
  } catch {
    return DRAWER_DEFAULT;
  }
}

export function saveDrawerWidth(width: number): void {
  try {
    globalThis.localStorage?.setItem(KEY, String(clampDrawerWidth(width)));
  } catch {
    // The width still applies this session; it just will not be remembered.
  }
}

/** Double-clicking the handle returns to the default, so a bad drag is always undoable. */
export function resetDrawerWidth(): number {
  saveDrawerWidth(DRAWER_DEFAULT);
  return DRAWER_DEFAULT;
}
