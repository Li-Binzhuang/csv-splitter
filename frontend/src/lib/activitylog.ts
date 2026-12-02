// A short, honest record of what the user just did — the last export, filter, sort
// or edit. The grid is the only evidence otherwise, and "我刚才的筛选生效了吗？"
// should not need DevTools. Kept small and pure so it can be asserted from a test.

export type ActivityKind = "open" | "filter" | "sort" | "export" | "edit";

export interface ActivityEntry {
  kind: ActivityKind;
  /** One line, already human: `筛选 city=CDMX`, `导出 CSV · 49,848 行`. */
  detail: string;
  /** Epoch milliseconds; the UI and tests both read it. */
  at: number;
  /** The request an export made, so the same export can be repeated or handed off. */
  url?: string;
  /** The view this entry applied, so it can be restored with one click. */
  replay?: { where: string; order: string };
  /** Which sheet the entry belongs to; replaying it on another sheet would lie. */
  path?: string;
  /**
   * Set when this change was taken back with 撤销. The row stays — "我做过这件事，后来撤销了"
   * is history worth keeping — but it stops looking like a live change.
   */
  withdrawnAt?: number;
}

export const ACTIVITY_KEY = "csvx.activity.v1";
export const ACTIVITY_CAP = 20;

/** Newest first, capped. Identical consecutive entries collapse into one. */
export function record(
  list: readonly ActivityEntry[],
  entry: ActivityEntry,
  cap: number = ACTIVITY_CAP,
): ActivityEntry[] {
  const head = list[0];
  if (head && head.kind === entry.kind && head.detail === entry.detail) {
    return [{ ...head, at: entry.at, url: entry.url ?? head.url }, ...list.slice(1)].slice(0, cap);
  }
  return [entry, ...list].slice(0, cap);
}

export function describe(entry: ActivityEntry): string {
  const time = new Date(entry.at);
  const clock = Number.isNaN(time.getTime())
    ? ""
    : `${String(time.getHours()).padStart(2, "0")}:${String(time.getMinutes()).padStart(2, "0")}`;
  const line = clock ? `${clock} ${entry.detail}` : entry.detail;
  return entry.withdrawnAt ? `${line}（已撤回）` : line;
}

/**
 * Marks the newest entry that has not already been withdrawn. Undo takes back the last
 * change, so exactly one row gets the mark — not the whole history of similar edits.
 */
export function markWithdrawn(list: readonly ActivityEntry[], at: number): ActivityEntry[] {
  const index = list.findIndex((entry) => !entry.withdrawnAt && entry.kind === "edit");
  if (index < 0) return [...list];
  const next = [...list];
  next[index] = { ...next[index], withdrawnAt: at };
  return next;
}

/** True when there is a live edit that a single undo would take back. */
export function hasLiveEdit(list: readonly ActivityEntry[]): boolean {
  return list.some((entry) => entry.kind === "edit" && !entry.withdrawnAt);
}

/** The last `count` lines, newest first — one string per line for a tooltip. */
export function summary(list: readonly ActivityEntry[], count = 3): string {
  return list
    .slice(0, count)
    .map(describe)
    .join("\n");
}

/** Both halves must be strings; anything else means "this entry has no view to restore". */
export function sanitizeReplay(raw: unknown): { where: string; order: string } | undefined {
  if (!raw || typeof raw !== "object") return undefined;
  const { where, order } = raw as { where?: unknown; order?: unknown };
  if (typeof where !== "string" || typeof order !== "string") return undefined;
  return { where, order };
}

export function load(storage: Pick<Storage, "getItem"> | undefined = globalThis.localStorage): ActivityEntry[] {
  try {
    const raw = storage?.getItem(ACTIVITY_KEY);
    if (!raw) return [];
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    return parsed
      .filter(
        (item): item is ActivityEntry =>
          Boolean(item) &&
          typeof (item as ActivityEntry).detail === "string" &&
          typeof (item as ActivityEntry).at === "number" &&
          ["open", "filter", "sort", "export", "edit"].includes((item as ActivityEntry).kind),
      )
      .map((entry) => {
        const clean: ActivityEntry = { ...entry };
        if (typeof entry.url !== "string" || entry.url === "") delete clean.url;
        // A replay that survived a schema change or a hand edit must be either complete or
        // absent — a button that cannot work is worse than no button.
        const replay = sanitizeReplay((entry as ActivityEntry).replay);
        if (replay) clean.replay = replay;
        else delete clean.replay;
        if (typeof clean.path !== "string" || clean.path === "") delete clean.path;
        if (typeof clean.withdrawnAt !== "number") delete clean.withdrawnAt;
        return clean;
      });
  } catch {
    return [];
  }
}

export function save(
  entries: readonly ActivityEntry[],
  storage: Pick<Storage, "setItem"> | undefined = globalThis.localStorage,
): void {
  try {
    storage?.setItem(ACTIVITY_KEY, JSON.stringify(entries));
  } catch {
    // A full or blocked storage must not break the edit that triggered the record.
  }
}

/** "清空操作记录" is two clicks: the first one says what will happen. */
export function clearPrompt(count: number): string {
  return count > 0
    ? `再点一次「清空操作记录」确认：将删除最近 ${count} 条（只删本机记录，不动表格数据）`
    : "操作记录已经是空的";
}

/** A pending clear stays armed for this long between the two clicks. */
export const CLEAR_CONFIRM_MS = 6000;

export function clearArmed(askedAt: number | null, now: number, windowMs = CLEAR_CONFIRM_MS): boolean {
  if (askedAt === null || !Number.isFinite(askedAt)) return false;
  return now - askedAt < windowMs;
}
