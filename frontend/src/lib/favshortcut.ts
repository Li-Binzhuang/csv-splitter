// Ctrl/Cmd+F focuses the favourites search box inside the dialog.

export function isSearchShortcut(key: string, ctrl: boolean, meta: boolean): boolean {
  return key.toLowerCase() === "f" && (ctrl || meta);
}

export function searchShortcutHint(): string {
  return "Ctrl+F 聚焦搜索，Esc 关闭。";
}
