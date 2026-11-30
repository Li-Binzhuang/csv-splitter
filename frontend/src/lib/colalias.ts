// Column aliases: a business name on the header while every operation still uses
// the sheet's real column name. Display-only, remembered per sheet.

export const COL_ALIAS_KEY = "csvx.colalias.v1";
export const ALIAS_MAX = 32;

export interface AliasMap {
  [path: string]: { [column: string]: string };
}

export function cleanAlias(value: string): string {
  return value.trim().replace(/\s+/g, " ").slice(0, ALIAS_MAX);
}

export function aliasFor(store: AliasMap, path: string, column: string): string {
  return store[path]?.[column] ?? "";
}

/** What the header shows: the alias when set, else the real name. */
export function displayName(store: AliasMap, path: string, column: string): string {
  return aliasFor(store, path, column) || column;
}

export function setAlias(store: AliasMap, path: string, column: string, alias: string): AliasMap {
  const forPath = { ...(store[path] ?? {}) };
  const clean = cleanAlias(alias);
  if (clean === "" || clean === column) delete forPath[column];
  else forPath[column] = clean;
  return { ...store, [path]: forPath };
}

export function loadAliases(): AliasMap {
  try {
    const raw = globalThis.localStorage?.getItem(COL_ALIAS_KEY);
    if (!raw) return {};
    const parsed: unknown = JSON.parse(raw);
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return {};
    const store: AliasMap = {};
    for (const [path, columns] of Object.entries(parsed as Record<string, unknown>)) {
      if (!columns || typeof columns !== "object" || Array.isArray(columns)) continue;
      const forPath: { [column: string]: string } = {};
      for (const [column, alias] of Object.entries(columns as Record<string, unknown>)) {
        if (typeof alias === "string" && cleanAlias(alias) !== "") forPath[column] = cleanAlias(alias);
      }
      store[path] = forPath;
    }
    return store;
  } catch {
    return {};
  }
}

export function saveAliases(store: AliasMap): void {
  try {
    globalThis.localStorage?.setItem(COL_ALIAS_KEY, JSON.stringify(store));
  } catch {
    // Blocked storage must not break the grid.
  }
}

export function aliasLabel(store: AliasMap, path: string, column: string): string {
  const alias = aliasFor(store, path, column);
  return alias === "" ? "原名" : `${column} → ${alias}`;
}
