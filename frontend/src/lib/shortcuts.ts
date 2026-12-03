// Keyboard help text, kept next to the code that implements the bindings so the
// overlay cannot advertise a key the table does not handle.

export interface Shortcut {
  keys: string;
  action: string;
}

export const SHORTCUTS: Shortcut[] = [
  { keys: "点击", action: "选中单元格（双击才开始编辑）" },
  { keys: "Shift+点击", action: "扩大选区" },
  { keys: "双击", action: "直接编辑这个单元格" },
  { keys: "↑ ↓ ← →", action: "移动当前单元格" },
  { keys: "Tab / Shift+Tab", action: "下一个 / 上一个单元格（换行）" },
  { keys: "Home / End", action: "跳到本行第一列 / 最后一列" },
  { keys: "Enter", action: "开始编辑；编辑中再按提交并显示预览" },
  { keys: "Esc", action: "取消编辑（不写入任何内容），并清掉选区与预览" },
  { keys: "Shift+滚轮", action: "左右滚动（单键鼠标也能横向翻）" },
  { keys: "行号框 + Enter", action: "跳到指定行（从 1 开始）" },
  { keys: "Ctrl+K", action: "命令面板（搜命令，不写语法）" },
  { keys: "Ctrl+Shift+F", action: "列出全部命中行" },
  { keys: "Ctrl+Shift+V", action: "粘贴（一次提交）" },
  { keys: "Ctrl+Shift+R", action: "切换冻结行数" },
  { keys: "Ctrl+Shift+C", action: "只看当前列" },
  { keys: "?", action: "打开这份帮助（输入框里不会被吞掉）" },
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
