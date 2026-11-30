// Keyboard help text, kept next to the code that implements the bindings so the
// overlay cannot advertise a key the table does not handle.

export interface Shortcut {
  keys: string;
  action: string;
}

export const SHORTCUTS: Shortcut[] = [
  { keys: "Click", action: "edit / select a cell" },
  { keys: "Shift+Click", action: "extend the selection rectangle" },
  { keys: "↑ ↓ ← →", action: "move the cursor cell" },
  { keys: "Tab / Shift+Tab", action: "next / previous cell, wrapping rows" },
  { keys: "Home / End", action: "first / last column of the row" },
  { keys: "Enter", action: "stage the edit preview" },
  { keys: "Esc", action: "cancel the edit, selection and preview" },
  { keys: "Row box + Enter", action: "jump to a 1-based row number" },
  { keys: "?", action: "open this help" },
];

/** "?" is the help key; Esc closes it. Shift+/ arrives as "?" already. */
export function isHelpKey(key: string): boolean {
  return key === "?";
}

export function isCloseKey(key: string): boolean {
  return key === "Escape";
}

export function shortcutCount(): number {
  return SHORTCUTS.length;
}
