// A user can label one column as text or number when the inferred kind reads wrong.
// This only changes the badge and the declared kind; values are never rewritten.

export const TYPE_OVERRIDE_KEY = "csvx.typeoverride.v1";

export type ForcedKind = "text" | "number";

export interface TypeOverrideStore {
  [path: string]: { [column: string]: ForcedKind };
}

export function isForcedKind(value: unknown): value is ForcedKind {
  return value === "text" || value === "number";
}

export function overrideFor(store: TypeOverrideStore, path: string, column: string): ForcedKind | null {
  const value = store[path]?.[column];
  return isForcedKind(value) ? value : null;
}

export function setTypeOverride(
  store: TypeOverrideStore,
  path: string,
  column: string,
  forced: ForcedKind | null,
): TypeOverrideStore {
  const forPath = { ...(store[path] ?? {}) };
  if (forced === null) delete forPath[column];
  else forPath[column] = forced;
  return { ...store, [path]: forPath };
}

export function effectiveKind(kind: string | undefined, forced: ForcedKind | null): string | undefined {
  return forced ?? kind;
}

export function overrideLabel(kind: string | undefined, forced: ForcedKind | null): string {
  if (forced) return `当前标记：${forced === "number" ? "数字" : "文本"}`;
  return `推断类型：${(kind ?? "text") === "number" ? "数字" : "文本"}`;
}

export function loadTypeOverrides(): TypeOverrideStore {
  try {
    const raw = globalThis.localStorage?.getItem(TYPE_OVERRIDE_KEY);
    if (!raw) return {};
    const parsed: unknown = JSON.parse(raw);
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return {};
    const store: TypeOverrideStore = {};
    for (const [path, value] of Object.entries(parsed as Record<string, unknown>)) {
      if (!value || typeof value !== "object" || Array.isArray(value)) continue;
      const columns: Record<string, ForcedKind> = {};
      for (const [column, forced] of Object.entries(value as Record<string, unknown>)) {
        if (isForcedKind(forced)) columns[column] = forced;
      }
      store[path] = columns;
    }
    return store;
  } catch {
    return {};
  }
}

export function saveTypeOverrides(store: TypeOverrideStore): void {
  try {
    globalThis.localStorage?.setItem(TYPE_OVERRIDE_KEY, JSON.stringify(store));
  } catch {
    // Blocked storage must not break the grid.
  }
}

export function restoreTypeLabel(forced: ForcedKind | null): string {
  return forced ? "恢复推断类型" : "当前已是推断类型";
}
