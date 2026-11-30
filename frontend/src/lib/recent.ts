// Recently opened files: a small LRU kept in localStorage. Pure list logic here;
// the storage call is a thin wrapper so tests never need a browser.

export interface RecentEntry {
  /** Path relative to the served root, as `/files` returned it. */
  path: string;
  /** Directory the file was listed from. */
  dir: string;
}

export const RECENT_KEY = "csvx.recent.v1";
export const RECENT_MAX = 5;

/** Move `entry` to the front, de-duplicating by path, and cap the list. */
export function pushRecent(
  list: RecentEntry[],
  entry: RecentEntry,
  max = RECENT_MAX,
): RecentEntry[] {
  const rest = list.filter((item) => item.path !== entry.path);
  return [entry, ...rest].slice(0, max);
}

/** Parse a stored payload defensively: unknown shapes become an empty list. */
export function parseRecent(raw: string | null): RecentEntry[] {
  if (!raw) return [];
  try {
    const value: unknown = JSON.parse(raw);
    if (!Array.isArray(value)) return [];
    const entries: RecentEntry[] = [];
    for (const item of value) {
      if (item && typeof item === "object") {
        const path = (item as { path?: unknown }).path;
        const dir = (item as { dir?: unknown }).dir;
        if (typeof path === "string" && path !== "" && typeof dir === "string") {
          entries.push({ path, dir });
        }
      }
    }
    return entries.slice(0, RECENT_MAX);
  } catch {
    return [];
  }
}

export function loadRecent(): RecentEntry[] {
  try {
    return parseRecent(globalThis.localStorage?.getItem(RECENT_KEY) ?? null);
  } catch {
    return [];
  }
}

export function saveRecent(list: RecentEntry[]): void {
  try {
    globalThis.localStorage?.setItem(RECENT_KEY, JSON.stringify(list));
  } catch {
    // A blocked/full storage must not break the workbench.
  }
}
