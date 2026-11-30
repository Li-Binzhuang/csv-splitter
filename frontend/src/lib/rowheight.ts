// Manual row height: drag the row-number header's bottom edge. One height applies
// to the whole sheet (the virtual scroller has a single row constant).

export const MIN_ROW_HEIGHT = 18;
export const MAX_ROW_HEIGHT = 80;
export const ROW_HEIGHTS_KEY = "csvx.rowheight.v1";

export interface HeightStore {
  [path: string]: number;
}

export function clampRowHeight(value: number | null | undefined): number | null {
  if (value === null || value === undefined) return null;
  if (!Number.isFinite(value)) return null;
  return Math.max(MIN_ROW_HEIGHT, Math.min(MAX_ROW_HEIGHT, Math.round(value)));
}

/** Height after a vertical drag from `start`; null never becomes a height. */
export function dragRowHeight(start: number, delta: number): number {
  return clampRowHeight(start + delta) ?? MIN_ROW_HEIGHT;
}

export function loadHeights(): HeightStore {
  try {
    const raw = globalThis.localStorage?.getItem(ROW_HEIGHTS_KEY);
    if (!raw) return {};
    const parsed: unknown = JSON.parse(raw);
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return {};
    const store: HeightStore = {};
    for (const [path, height] of Object.entries(parsed as Record<string, unknown>)) {
      const clamped = clampRowHeight(typeof height === "number" ? height : null);
      if (clamped !== null) store[path] = clamped;
    }
    return store;
  } catch {
    return {};
  }
}

export function saveHeights(store: HeightStore): void {
  try {
    globalThis.localStorage?.setItem(ROW_HEIGHTS_KEY, JSON.stringify(store));
  } catch {
    // Blocked storage must not break the grid.
  }
}

export function setStoredHeight(store: HeightStore, path: string, height: number): HeightStore {
  return { ...store, [path]: clampRowHeight(height) ?? MIN_ROW_HEIGHT };
}

export function clearStoredHeight(store: HeightStore, path: string): HeightStore {
  const next = { ...store };
  delete next[path];
  return next;
}
