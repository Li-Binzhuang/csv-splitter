// Freeze panes: rows and columns are chosen together, and the dialog's preview
// must match the grid exactly — N frozen rows cross M frozen columns.

import { FROZEN_ROW_OPTIONS } from "./frozenrows.ts";

export const MAX_FREEZE_COLS = 5;

/** The column counts the dialog offers: 0..min(5, visible columns). */
export function freezeColOptions(visibleColumns: readonly string[]): number[] {
  const max = Math.min(MAX_FREEZE_COLS, visibleColumns.length);
  return Array.from({ length: max + 1 }, (_, index) => index);
}

export function freezeRowOptions(): number[] {
  return [...FROZEN_ROW_OPTIONS];
}

/** Snap an arbitrary row count to the nearest offered option (never above max). */
export function clampFreezeRows(rows: number): number {
  if (!Number.isFinite(rows)) return 0;
  const allowed = freezeRowOptions();
  const wanted = Math.max(0, Math.round(rows));
  let best = 0;
  for (const option of allowed) if (option <= wanted) best = option;
  return best;
}

export interface FreezePanePlan {
  rows: number;
  /** The leading columns to pin, in sheet order. */
  columns: string[];
}

/** Exactly what the grid will freeze for a row count and a column count. */
export function freezePanePlan(
  rows: number,
  cols: number,
  visibleColumns: readonly string[],
): FreezePanePlan {
  const frozenRows = clampFreezeRows(rows);
  const count = Math.max(0, Math.min(Math.round(cols) || 0, visibleColumns.length, MAX_FREEZE_COLS));
  return { rows: frozenRows, columns: visibleColumns.slice(0, count) };
}

/** "冻结 2 行 × 3 列" / "只冻结 2 行" / "未冻结". */
export function paneSummary(rows: number, cols: number): string {
  const hasRows = rows > 0;
  const hasCols = cols > 0;
  if (!hasRows && !hasCols) return "未冻结";
  if (hasRows && hasCols) return `冻结 ${rows} 行 × ${cols} 列`;
  if (hasRows) return `只冻结 ${rows} 行`;
  return `只冻结 ${cols} 列`;
}

/** True when the preview cell at (rowIndex, colIndex) sits inside the frozen pane. */
export function paneCellFrozen(rowIndex: number, colIndex: number, rows: number, cols: number): boolean {
  return rowIndex < rows || colIndex < cols;
}

/**
 * Row/column counts of an existing frozen state, read back from the grid's own
 * data — used by tests and the dialog to show what is frozen right now.
 */
export function frozenCounts(
  frozenRows: number,
  frozenColumns: readonly string[],
  visibleColumns: readonly string[],
): { rows: number; cols: number } {
  const cols = frozenColumns.filter((column) => visibleColumns.includes(column)).length;
  return { rows: clampFreezeRows(frozenRows), cols: Math.min(cols, MAX_FREEZE_COLS) };
}

/** Frozen rows persisted per sheet, so a reload keeps the pane. */
export const FROZEN_ROWS_KEY = "csvx.frozenrows.v1";
export type FrozenRowStore = Record<string, number>;

export function rowsFor(store: FrozenRowStore, path: string): number {
  return clampFreezeRows(store[path] ?? 0);
}

export function withRows(store: FrozenRowStore, path: string, rows: number): FrozenRowStore {
  const next = { ...store };
  const safe = clampFreezeRows(rows);
  if (safe === 0) delete next[path];
  else next[path] = safe;
  return next;
}

export function parseRowStore(raw: string | null): FrozenRowStore {
  if (!raw) return {};
  try {
    const value: unknown = JSON.parse(raw);
    if (!value || typeof value !== "object" || Array.isArray(value)) return {};
    const store: FrozenRowStore = {};
    for (const [path, rows] of Object.entries(value as Record<string, unknown>)) {
      if (typeof rows !== "number") continue;
      const safe = clampFreezeRows(rows);
      if (safe > 0) store[path] = safe;
    }
    return store;
  } catch {
    return {};
  }
}

export function loadRowStore(): FrozenRowStore {
  try {
    return parseRowStore(globalThis.localStorage?.getItem(FROZEN_ROWS_KEY) ?? null);
  } catch {
    return {};
  }
}

export function saveRowStore(store: FrozenRowStore): void {
  try {
    globalThis.localStorage?.setItem(FROZEN_ROWS_KEY, JSON.stringify(store));
  } catch {
    // Blocked storage must not break the grid.
  }
}
