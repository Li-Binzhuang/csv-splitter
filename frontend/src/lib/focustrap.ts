// A floating drawer sits on top of a dimmed table. Tabbing out of it lands on controls
// the user cannot even see clearly, so while it floats the focus stays inside — unless
// something opened on top of it, which then owns the keyboard.

export interface TrapFacts {
  /** The drawer is floating over the table (narrow viewport). */
  overlay: boolean;
  /** How many focusable controls the drawer currently has. */
  count: number;
  /** Where focus is right now: -1 when it is outside the drawer. */
  index: number;
  /** Shift+Tab. */
  backwards: boolean;
}

/**
 * Where focus should go next. `null` means "let the browser do it": focus is already
 * inside and there is somewhere left to go, or there is nothing to trap.
 */
export function trapNext(facts: TrapFacts): number | null {
  if (!facts.overlay || facts.count <= 0) return null;
  if (facts.index < 0) return facts.backwards ? facts.count - 1 : 0;
  if (!facts.backwards && facts.index >= facts.count - 1) return 0;
  if (facts.backwards && facts.index <= 0) return facts.count - 1;
  return null;
}

/**
 * Where focus should go when a floating drawer opens. On a wide screen the drawer shares
 * the row with the table and stealing focus would be rude; only the overlay version is a
 * real interruption, and there the keyboard is useless until focus arrives.
 */
export function focusOnOpen(overlay: boolean, focusAlreadyInside: boolean): boolean {
  return overlay && !focusAlreadyInside;
}

/** Whether focus should be handed back to whatever had it before the drawer opened. */
export function restoreOnClose(hadFocus: boolean): boolean {
  return hadFocus;
}
