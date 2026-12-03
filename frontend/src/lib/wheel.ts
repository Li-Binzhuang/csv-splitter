// A trackpad sends horizontal intent as `deltaX`, but a plain mouse wheel never does:
// the only way to scroll sideways with one is Shift+wheel — the convention every other
// spreadsheet follows. The browser does not do it for us inside a scroll container, so the
// grid has to read the gesture and turn it into horizontal motion itself.

export interface WheelIntent {
  /** Pixels to scroll sideways. */
  x: number;
  /** Pixels to scroll up/down. */
  y: number;
}

export function wheelIntent(event: {
  deltaX: number;
  deltaY: number;
  shiftKey: boolean;
}): WheelIntent {
  const dx = Number.isFinite(event.deltaX) ? event.deltaX : 0;
  const dy = Number.isFinite(event.deltaY) ? event.deltaY : 0;
  // Shift turns a vertical wheel sideways. A real horizontal delta (trackpad) already
  // says what it wants, so it is left alone even when Shift is held.
  if (event.shiftKey && Math.abs(dx) < Math.abs(dy)) return { x: dy, y: 0 };
  return { x: dx, y: dy };
}

/** True when the grid should handle the gesture itself rather than let the browser do it. */
export function wheelIsHorizontal(intent: WheelIntent): boolean {
  return Math.abs(intent.x) > Math.abs(intent.y);
}
