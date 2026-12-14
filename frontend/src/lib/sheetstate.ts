// Closing a sheet should not leave its local state behind. A view, a lock and a view
// history are per-sheet facts, and a user who closed the tab expects them gone — not
// sitting in localStorage until the browser is cleared.

export const FORGET_KEYS = [
  "csvx.view.v1",
  "csvx.locked.v1",
  "csvx.viewhistory.v1",
] as const;

/** The record without `path`; anything that is not an object comes back unchanged. */
export function withoutPath(value: unknown, path: string): unknown {
  if (!value || typeof value !== "object" || Array.isArray(value)) return value;
  const next: Record<string, unknown> = { ...(value as Record<string, unknown>) };
  delete next[path];
  return next;
}

export interface ForgetResult {
  /** Keys whose value actually changed. */
  changed: string[];
  /** Keys that had to be dropped because they became empty (or unreadable). */
  removed: string[];
}

/**
 * Remove `path` from every per-sheet store. An entry that becomes empty is removed
 * outright so the key does not linger as `{}`.
 */
export function forgetSheet(
  path: string,
  storage: Pick<Storage, "getItem" | "setItem" | "removeItem"> | undefined = globalThis.localStorage,
  keys: readonly string[] = FORGET_KEYS,
): ForgetResult {
  const changed: string[] = [];
  const removed: string[] = [];
  for (const key of keys) {
    let raw: string | null = null;
    try {
      raw = storage?.getItem(key) ?? null;
    } catch {
      raw = null;
    }
    if (raw === null) continue;
    let parsed: unknown;
    try {
      parsed = JSON.parse(raw);
    } catch {
      continue;
    }
    const next = withoutPath(parsed, path);
    const empty = next && typeof next === "object" && Object.keys(next).length === 0;
    try {
      if (empty) {
        storage?.removeItem(key);
        removed.push(key);
      } else if (JSON.stringify(next) !== JSON.stringify(parsed)) {
        storage?.setItem(key, JSON.stringify(next));
        changed.push(key);
      }
    } catch {
      // A blocked storage must not break closing a tab.
    }
  }
  return { changed, removed };
}

/** What the user is told when a staged edit is thrown away without writing. */
export function cancelStagedMessage(): string {
  return "已放弃这次编辑，文件没有改动";
}

export type PreviewKeyAction = "apply" | "discard" | null;

/**
 * The preview panel's keyboard contract: Esc throws the staged edit away, Ctrl/⌘+Enter
 * writes it. Anything else is left to the caller, so typing still works.
 */
export function previewKeyAction(event: {
  key: string;
  ctrlKey?: boolean;
  metaKey?: boolean;
  altKey?: boolean;
  shiftKey?: boolean;
}): PreviewKeyAction {
  if (event.key === "Escape" && !event.ctrlKey && !event.metaKey && !event.altKey) {
    return "discard";
  }
  if (event.key === "Enter" && (event.ctrlKey || event.metaKey) && !event.shiftKey && !event.altKey) {
    return "apply";
  }
  return null;
}

/**
 * 暂存之后必须说一句。
 *
 * 单元格里按回车只是**暂存**（预览），要 ⌘/Ctrl+回车才写入。实测：按完回车提示栏是空的，
 * 用户会以为已经保存了——这是「改完不知道改没改」，比报错更糟（`docs/DAY_WORKFLOW_AUDIT.md` 有记录）。
 */
export function stagedNotice(column: string, value: string): string {
  const shown = value.length > 24 ? `${value.slice(0, 24)}…` : value;
  return `已暂存：${column} → ${JSON.stringify(shown)}；按 ⌘/Ctrl+回车应用，Esc 放弃（文件还没改）`;
}
