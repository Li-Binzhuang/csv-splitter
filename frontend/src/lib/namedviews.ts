// Named views: an explicit, reusable selection of filter+sort, saved by a name
// the user chooses. They are local per sheet and never touch the backend.

export const NAMED_VIEWS_KEY = "csvx.namedviews.v1";
export const NAME_MAX = 20;

export interface NamedView {
  name: string;
  where: string;
  order: string;
}

export interface NamedMap {
  [path: string]: NamedView[];
}

export function cleanName(value: string): string {
  return value.trim().replace(/\s+/g, " ").slice(0, NAME_MAX);
}

/** Saving an existing name replaces it in place; a new name goes to the front. */
export function upsertNamed(map: NamedMap, path: string, view: NamedView): NamedMap {
  const name = cleanName(view.name);
  if (name === "") return map;
  const existing = map[path] ?? [];
  const rest = existing.filter((entry) => entry.name !== name);
  return { ...map, [path]: [{ name, where: view.where, order: view.order }, ...rest] };
}

export function removeNamed(map: NamedMap, path: string, name: string): NamedMap {
  return { ...map, [path]: (map[path] ?? []).filter((entry) => entry.name !== name) };
}

export function findNamed(map: NamedMap, path: string, name: string): NamedView | null {
  return (map[path] ?? []).find((entry) => entry.name === name) ?? null;
}

export function loadNamed(): NamedMap {
  try {
    const raw = globalThis.localStorage?.getItem(NAMED_VIEWS_KEY);
    if (!raw) return {};
    const parsed: unknown = JSON.parse(raw);
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return {};
    const map: NamedMap = {};
    for (const [path, list] of Object.entries(parsed as Record<string, unknown>)) {
      if (!Array.isArray(list)) continue;
      const entries: NamedView[] = [];
      for (const item of list) {
        if (!item || typeof item !== "object") continue;
        const entry = item as Record<string, unknown>;
        const name = typeof entry.name === "string" ? cleanName(entry.name) : "";
        if (name === "" || typeof entry.where !== "string" || typeof entry.order !== "string") continue;
        entries.push({ name, where: entry.where, order: entry.order });
      }
      map[path] = entries;
    }
    return map;
  } catch {
    return {};
  }
}

export function saveNamed(map: NamedMap): void {
  try {
    globalThis.localStorage?.setItem(NAMED_VIEWS_KEY, JSON.stringify(map));
  } catch {
    // Blocked storage must not break the grid.
  }
}

/** Live hint before saving: empty, overwrite, or a fresh name. */
export function nameHint(value: string, existing: readonly string[]): string {
  const clean = cleanName(value);
  if (clean === "") return "名称不能为空";
  if (existing.includes(clean)) return `同名视图「${clean}」将覆盖`;
  return `将保存为「${clean}」`;
}

export function canSaveName(value: string): boolean {
  return cleanName(value) !== "";
}
