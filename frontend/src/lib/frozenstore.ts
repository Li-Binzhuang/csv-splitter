// Which leading columns a sheet keeps pinned. Stored per path in localStorage;
// the backend layout can also carry frozen columns, so this is an override.

export const FROZEN_STORE_V1 = "csvx.frozencolumns.v1";

export function freezePrefix(columns: readonly string[], count: number): string[] {
  const limit = Math.max(0, Math.min(columns.length, Math.trunc(count)));
  return columns.slice(0, limit);
}

export function parseFrozenStore(raw: string | null): Record<string, string[]> {
  if (!raw) return {};
  try {
    const value: unknown = JSON.parse(raw);
    if (typeof value !== "object" || value === null) return {};
    const out: Record<string, string[]> = {};
    for (const [key, entry] of Object.entries(value)) {
      if (Array.isArray(entry) && entry.every((item) => typeof item === "string")) {
        out[key] = entry;
      }
    }
    return out;
  } catch {
    return {};
  }
}

export function setFrozenFor(
  store: Record<string, string[]>,
  path: string,
  columns: readonly string[],
): Record<string, string[]> {
  return { ...store, [path]: [...columns] };
}

export function frozenFor(store: Record<string, string[]>, path: string): string[] | null {
  return store[path] ?? null;
}

// Frozen *rows* are a leading run of rows, so the value is a count, not a list of names.
// They live under their own key: the column store is a list-per-sheet, and mixing the two
// shapes in one key would need a migration for every user who already has one.

export const FROZEN_ROWS_V1 = "csvx.frozenrows.v1";

export function parseFrozenRows(raw: string | null): Record<string, number> {
  if (!raw) return {};
  try {
    const value: unknown = JSON.parse(raw);
    if (typeof value !== "object" || value === null) return {};
    const out: Record<string, number> = {};
    for (const [key, entry] of Object.entries(value)) {
      if (typeof entry === "number" && Number.isFinite(entry) && entry >= 0) {
        out[key] = Math.trunc(entry);
      }
    }
    return out;
  } catch {
    return {};
  }
}

export function setFrozenRowsFor(
  store: Record<string, number>,
  path: string,
  rows: number,
): Record<string, number> {
  const safe = Number.isFinite(rows) ? Math.max(0, Math.trunc(rows)) : 0;
  return { ...store, [path]: safe };
}

export function frozenRowsFor(store: Record<string, number>, path: string): number | null {
  return store[path] ?? null;
}
