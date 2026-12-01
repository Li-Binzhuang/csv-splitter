// Replies on a cell note: the note text stays where it was, each reply is one
// more line of the same thread, keyed by sheet + A1 address. Browser-local only.

export interface CellReply {
  text: string;
  /** ISO timestamp; the dialog shows the time next to the text. */
  at: string;
}

/** One thread per cell address, per sheet. */
export type ReplyStore = Record<string, Record<string, CellReply[]>>;

export const REPLIES_KEY = "csvx.replies.v1";
export const REPLY_MAX = 500;

export function cleanReply(text: string): string {
  return text.trim().slice(0, REPLY_MAX);
}

export function repliesFor(store: ReplyStore, path: string, address: string): CellReply[] {
  return store[path]?.[address] ?? [];
}

/** Append one reply; an empty text is refused and leaves the store untouched. */
export function addReply(
  store: ReplyStore,
  path: string,
  address: string,
  text: string,
  at = new Date().toISOString(),
): ReplyStore {
  const body = cleanReply(text);
  if (body === "") return store;
  const thread = repliesFor(store, path, address);
  return {
    ...store,
    [path]: { ...(store[path] ?? {}), [address]: [...thread, { text: body, at }] },
  };
}

export function removeReply(
  store: ReplyStore,
  path: string,
  address: string,
  index: number,
): ReplyStore {
  const thread = repliesFor(store, path, address);
  if (index < 0 || index >= thread.length) return store;
  const next = thread.filter((_, position) => position !== index);
  return withThread(store, path, address, next);
}

export function withThread(
  store: ReplyStore,
  path: string,
  address: string,
  thread: readonly CellReply[],
): ReplyStore {
  const forPath = { ...(store[path] ?? {}) };
  if (thread.length === 0) delete forPath[address];
  else forPath[address] = [...thread];
  const next: ReplyStore = { ...store };
  if (Object.keys(forPath).length === 0) delete next[path];
  else next[path] = forPath;
  return next;
}

/** Drop a whole thread (used when the note itself is deleted). */
export function clearThread(store: ReplyStore, path: string, address: string): ReplyStore {
  return withThread(store, path, address, []);
}

export function replyCount(store: ReplyStore, path: string, address: string): number {
  return repliesFor(store, path, address).length;
}

/** Total replies on a sheet — the list header's number. */
export function sheetReplyCount(store: ReplyStore, path: string): number {
  return Object.values(store[path] ?? {}).reduce((sum, thread) => sum + thread.length, 0);
}

/** "3 条回复" / "还没有回复". */
export function replyCountLabel(count: number): string {
  return count === 0 ? "还没有回复" : `${count} 条回复`;
}

/** "2026-12-01 11:24" — the dialog's stamp, local time. */
export function replyTimeLabel(at: string): string {
  if (at.trim() === "") return "";
  const date = new Date(at);
  if (Number.isNaN(date.getTime())) return at;
  const pad = (value: number) => String(value).padStart(2, "0");
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

export function parseReplyStore(raw: string | null): ReplyStore {
  if (!raw) return {};
  try {
    const value: unknown = JSON.parse(raw);
    if (!value || typeof value !== "object" || Array.isArray(value)) return {};
    const store: ReplyStore = {};
    for (const [path, threads] of Object.entries(value as Record<string, unknown>)) {
      if (!threads || typeof threads !== "object" || Array.isArray(threads)) continue;
      const forPath: Record<string, CellReply[]> = {};
      for (const [address, thread] of Object.entries(threads as Record<string, unknown>)) {
        if (!Array.isArray(thread)) continue;
        const replies: CellReply[] = [];
        for (const item of thread) {
          if (!item || typeof item !== "object") continue;
          const entry = item as Record<string, unknown>;
          const text = typeof entry.text === "string" ? cleanReply(entry.text) : "";
          if (text === "") continue;
          replies.push({ text, at: typeof entry.at === "string" ? entry.at : "" });
        }
        if (replies.length > 0) forPath[address] = replies;
      }
      if (Object.keys(forPath).length > 0) store[path] = forPath;
    }
    return store;
  } catch {
    return {};
  }
}

export function loadReplies(): ReplyStore {
  try {
    return parseReplyStore(globalThis.localStorage?.getItem(REPLIES_KEY) ?? null);
  } catch {
    return {};
  }
}

export function saveReplies(store: ReplyStore): void {
  try {
    globalThis.localStorage?.setItem(REPLIES_KEY, JSON.stringify(store));
  } catch {
    // Blocked storage must not break the grid.
  }
}
