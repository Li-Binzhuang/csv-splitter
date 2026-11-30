// Per-column data-bar visibility: the grid's bars are display-only, so hiding
// one column's bars is just a local set, remembered per sheet.

export const BAR_HIDDEN_KEY = "csvx.barshidden.v1";

export interface BarHiddenStore {
  [path: string]: string[];
}

export function barsHiddenFor(store: BarHiddenStore, path: string): string[] {
  return store[path] ?? [];
}

export function isColumnBarHidden(store: BarHiddenStore, path: string, column: string): boolean {
  return barsHiddenFor(store, path).includes(column);
}

export function toggleColumnBar(store: BarHiddenStore, path: string, column: string): BarHiddenStore {
  const current = barsHiddenFor(store, path);
  const next = current.includes(column)
    ? current.filter((entry) => entry !== column)
    : [...current, column];
  return { ...store, [path]: next };
}

export function columnBarLabel(hidden: boolean): string {
  return hidden ? "显示本列数据条" : "隐藏本列数据条";
}

export function loadBarHidden(): BarHiddenStore {
  try {
    const raw = globalThis.localStorage?.getItem(BAR_HIDDEN_KEY);
    if (!raw) return {};
    const parsed: unknown = JSON.parse(raw);
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return {};
    const store: BarHiddenStore = {};
    for (const [path, value] of Object.entries(parsed as Record<string, unknown>)) {
      if (Array.isArray(value)) store[path] = value.filter((entry): entry is string => typeof entry === "string");
    }
    return store;
  } catch {
    return {};
  }
}

export function saveBarHidden(store: BarHiddenStore): void {
  try {
    globalThis.localStorage?.setItem(BAR_HIDDEN_KEY, JSON.stringify(store));
  } catch {
    // Blocked storage must not break the grid.
  }
}
