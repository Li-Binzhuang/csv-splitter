// Manual column widths: drag the header edge, double-click to return to autofit.
// Widths are display-only and remembered per sheet.

import { MAX_COLUMN_WIDTH, MIN_COLUMN_WIDTH } from "./widths.ts";

export const WIDTHS_KEY = "csvx.widths.v1";

export interface WidthStore {
  [path: string]: { [column: string]: number };
}

export function clampWidth(value: number): number {
  if (!Number.isFinite(value)) return MIN_COLUMN_WIDTH;
  return Math.max(MIN_COLUMN_WIDTH, Math.min(MAX_COLUMN_WIDTH, Math.round(value)));
}

/** Width after dragging `delta` pixels from `start`, clamped to the grid range. */
export function dragWidth(start: number, delta: number): number {
  return clampWidth(start + delta);
}

export function storedWidths(store: WidthStore, path: string): { [column: string]: number } {
  return store[path] ?? {};
}

export function setStoredWidth(
  store: WidthStore,
  path: string,
  column: string,
  width: number,
): WidthStore {
  return { ...store, [path]: { ...(store[path] ?? {}), [column]: clampWidth(width) } };
}

export function clearStoredWidth(store: WidthStore, path: string, column: string): WidthStore {
  const forPath = { ...(store[path] ?? {}) };
  delete forPath[column];
  return { ...store, [path]: forPath };
}

export function loadWidths(): WidthStore {
  try {
    const raw = globalThis.localStorage?.getItem(WIDTHS_KEY);
    if (!raw) return {};
    const parsed: unknown = JSON.parse(raw);
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return {};
    const store: WidthStore = {};
    for (const [path, values] of Object.entries(parsed as Record<string, unknown>)) {
      if (!values || typeof values !== "object" || Array.isArray(values)) continue;
      const widths: { [column: string]: number } = {};
      for (const [column, width] of Object.entries(values as Record<string, unknown>)) {
        if (typeof width === "number" && Number.isFinite(width)) widths[column] = clampWidth(width);
      }
      store[path] = widths;
    }
    return store;
  } catch {
    return {};
  }
}

export function saveWidths(store: WidthStore): void {
  try {
    globalThis.localStorage?.setItem(WIDTHS_KEY, JSON.stringify(store));
  } catch {
    // Blocked storage must not break the grid.
  }
}

/** Freeze one column at its current width; the store keeps it across reloads. */
export function lockWidth(
  store: WidthStore,
  path: string,
  column: string,
  width: number,
): { store: WidthStore; width: number } {
  const locked = clampWidth(width);
  return { store: setStoredWidth(store, path, column, locked), width: locked };
}

export function isWidthLocked(store: WidthStore, path: string, column: string): boolean {
  return typeof store[path]?.[column] === "number";
}
