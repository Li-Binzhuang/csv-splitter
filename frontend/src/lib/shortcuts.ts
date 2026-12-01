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
  { keys: "Ctrl+K", action: "命令面板（搜命令，不写语法）" },
  { keys: "Ctrl+Shift+F", action: "find all（列出命中行）" },
  { keys: "Ctrl+Shift+V", action: "paste（TSV 一次事务）" },
  { keys: "Ctrl+Shift+R", action: "cycle frozen rows" },
  { keys: "Ctrl+Shift+C", action: "只看当前列" },
  { keys: "?", action: "open this help" },
];

export type ShortcutAction = "find-all" | "paste" | "freeze-rows" | "focus-column";

const COMBOS: Record<string, ShortcutAction> = {
  f: "find-all",
  v: "paste",
  r: "freeze-rows",
  c: "focus-column",
};

/** Ctrl (or Cmd) + Shift + key; everything else is left to the grid. */
export function resolveShortcut(
  key: string,
  modifiers: { ctrlKey?: boolean; metaKey?: boolean; shiftKey?: boolean; altKey?: boolean } = {},
): ShortcutAction | null {
  if (modifiers.altKey) return null;
  if (!modifiers.shiftKey) return null;
  if (!modifiers.ctrlKey && !modifiers.metaKey) return null;
  return COMBOS[key.toLowerCase()] ?? null;
}

/** Ctrl/Cmd + K opens the command palette. */
export function isPaletteKey(key: string, modifiers: { ctrlKey?: boolean; metaKey?: boolean } = {}): boolean {
  return key.toLowerCase() === "k" && Boolean(modifiers.ctrlKey || modifiers.metaKey);
}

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

/** Case-insensitive search across keys and actions; empty query returns all. */
export function filterShortcuts(query: string, shortcuts: readonly Shortcut[] = SHORTCUTS): Shortcut[] {
  const needle = query.trim().toLowerCase();
  if (needle === "") return [...shortcuts];
  return shortcuts.filter(
    (shortcut) =>
      shortcut.keys.toLowerCase().includes(needle) ||
      shortcut.action.toLowerCase().includes(needle),
  );
}

export function shortcutSearchLabel(count: number, total: number): string {
  return `${count} / ${total} 条快捷键`;
}
