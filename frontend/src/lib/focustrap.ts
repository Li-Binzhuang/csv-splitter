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

export interface FocusCandidate {
  /** The control lives in the drawer's header (the corner 关闭 button), not in the panel. */
  header: boolean;
}

/**
 * Which control should take focus when a floating drawer opens. The drawer's own 关闭 button
 * sits in the top-right corner, but the reason the panel was opened is the panel: land on its
 * first control instead, so Enter acts on the work rather than dismissing it. A panel with no
 * control of its own falls back to the header, because focus left outside would be worse.
 */
export function preferredFocusIndex(controls: FocusCandidate[]): number {
  if (controls.length === 0) return -1;
  const body = controls.findIndex((control) => !control.header);
  return body === -1 ? 0 : body;
}

/** Whether focus should be handed back to whatever had it before the drawer opened. */
export function restoreOnClose(hadFocus: boolean): boolean {
  return hadFocus;
}

/**
 * Which element in a freshly opened drawer should take focus. The header's 关闭 button is
 * the first control in DOM order, but "close the thing I just opened" is the least likely
 * next action; the panel's own content is what the user came for. Fall back to the whole
 * drawer only when the content area has nothing focusable.
 */
export function focusTargetScope(hasContentTarget: boolean): "content" | "drawer" {
  return hasContentTarget ? "content" : "drawer";
}

/**
 * Should focus go back to whatever opened the surface?
 *
 * Two facts decide it, and both have to be true: focus was still inside when it closed (the reader did not move on),
 * and there is something to return to (the trigger may be gone — the row was deleted, the dialog replaced itself).
 * Kept here rather than inline so the decision can be tested without a browser.
 */
export function shouldRestoreFocus(facts: { focusWasInside: boolean; hasOrigin: boolean }): boolean {
  return facts.focusWasInside && facts.hasOrigin;
}

export interface DialogControl {
  /** The control is a text field (input/select/textarea). */
  field: boolean;
  /** The control is the dialog's main action, not its escape hatch. */
  primary: boolean;
  /** The control is available (not disabled, visible). */
  enabled: boolean;
}

/**
 * Where focus lands when a dialog opens.
 *
 * The first field, because filling something in is why the dialog opened. With no field, the *main action* — a dialog made
 * only of buttons used to focus whichever came first, and in a destructive dialog that is 取消, so Enter dismissed instead of
 * acting. When no control is marked primary the first one wins, which keeps the old behaviour for dialogs that only have one.
 *
 * A destructive dialog deliberately leaves 取消 un-marked and 删除 also un-marked: focus stays on 取消, because Enter should
 * not delete a view.
 */
export function dialogInitialFocus(controls: readonly DialogControl[]): number {
  const usable = controls.map((control, index) => ({ control, index })).filter(({ control }) => control.enabled);
  if (usable.length === 0) return -1;
  const field = usable.find(({ control }) => control.field);
  if (field) return field.index;
  const primary = usable.find(({ control }) => control.primary);
  return primary ? primary.index : usable[0].index;
}
