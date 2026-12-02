// The narrow-screen drawer covers the table, so it needs a way out that does not depend on
// finding the 关闭 button inside it. Two gestures: click the dimmed table, or press Escape.
// Both must yield to anything opened *on top* of the drawer — Escape there belongs to that
// dialog, not to the panel behind it.

export interface EscapeFacts {
  /** The drawer is floating over the table (narrow viewport). */
  overlay: boolean;
  /** A dialog, the help sheet or the command palette is on top. */
  dialogOpen: boolean;
}

export function escapeClosesDrawer(facts: EscapeFacts): boolean {
  if (!facts.overlay) return false;
  // The inner surface owns Escape while it is open; closing both at once would be a surprise.
  return !facts.dialogOpen;
}

/** The scrim is only drawn for an overlaid drawer: on a wide screen nothing is covered. */
export function showsScrim(overlay: boolean, drawerOpen: boolean): boolean {
  return overlay && drawerOpen;
}
