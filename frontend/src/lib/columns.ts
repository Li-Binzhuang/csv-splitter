// Column visibility, persisted per file. Hiding is presentation only: `/rows`
// still returns every column, so no data is lost and nothing is recomputed.

export const HIDDEN_KEY = "csvx.hidden.v1";

export interface HiddenMap {
  [path: string]: string[];
}

export function toggleHidden(hidden: string[], name: string): string[] {
  return hidden.includes(name)
    ? hidden.filter((column) => column !== name)
    : [...hidden, name];
}

/** Visible columns keep the backend's order; unknown hidden names are ignored. */
export function visibleColumns(columns: string[], hidden: string[]): string[] {
  return columns.filter((column) => !hidden.includes(column));
}

/** Never hide every column: the grid needs at least one. */
export function toggleVisible(
  columns: string[],
  hidden: string[],
  name: string,
): string[] {
  const next = toggleHidden(hidden, name);
  if (visibleColumns(columns, next).length === 0) return hidden;
  return next;
}

export function hiddenFor(map: HiddenMap, path: string): string[] {
  const list = map[path];
  return Array.isArray(list) ? list.filter((item) => typeof item === "string") : [];
}

export function setHiddenFor(map: HiddenMap, path: string, hidden: string[]): HiddenMap {
  return { ...map, [path]: hidden };
}

export function loadHidden(): HiddenMap {
  try {
    const raw = globalThis.localStorage?.getItem(HIDDEN_KEY);
    if (!raw) return {};
    const value: unknown = JSON.parse(raw);
    if (!value || typeof value !== "object" || Array.isArray(value)) return {};
    const map: HiddenMap = {};
    for (const [path, list] of Object.entries(value as Record<string, unknown>)) {
      if (Array.isArray(list)) {
        map[path] = list.filter((item): item is string => typeof item === "string");
      }
    }
    return map;
  } catch {
    return {};
  }
}

export function saveHidden(map: HiddenMap): void {
  try {
    globalThis.localStorage?.setItem(HIDDEN_KEY, JSON.stringify(map));
  } catch {
    // Blocked storage must not break the table.
  }
}
