// Saved filter sets: clauses plus the all/any mode. Applying one replaces the
// active filter but never touches sorting or the journal.

export const FILTER_FAV_V1 = "csvx.filterfav.v1";

export interface FilterFavourite {
  name: string;
  path: string;
  clauses: string[];
  mode: "all" | "any";
}

export type FilterFavMap = Record<string, FilterFavourite>;

export function parseFilterFavs(raw: string | null): FilterFavMap {
  if (!raw) return {};
  try {
    const value: unknown = JSON.parse(raw);
    if (typeof value !== "object" || value === null) return {};
    const out: FilterFavMap = {};
    for (const [key, entry] of Object.entries(value)) {
      if (typeof entry !== "object" || entry === null) continue;
      const item = entry as Record<string, unknown>;
      out[key] = {
        name: typeof item.name === "string" ? item.name : key,
        path: typeof item.path === "string" ? item.path : "",
        clauses: Array.isArray(item.clauses) ? item.clauses.filter((v) => typeof v === "string") : [],
        mode: item.mode === "any" ? "any" : "all",
      };
    }
    return out;
  } catch {
    return {};
  }
}

export function saveFilterFav(map: FilterFavMap, fav: FilterFavourite): FilterFavMap {
  return { ...map, [fav.name]: fav };
}

export function removeFilterFav(map: FilterFavMap, name: string): FilterFavMap {
  const next = { ...map };
  delete next[name];
  return next;
}

export function filterFavsFor(map: FilterFavMap, path: string): FilterFavourite[] {
  return Object.values(map)
    .filter((fav) => fav.path === path)
    .sort((a, b) => a.name.localeCompare(b.name));
}

export function favLabel(fav: FilterFavourite): string {
  if (fav.clauses.length === 0) return "无筛选";
  return `${fav.clauses.length} 条 · ${fav.mode === "any" ? "任一" : "全部"}`;
}

/** Empty-state copy: one hint when this sheet has no saved filter sets. */
export function favEmptyHint(): string {
  return "本表还没有收藏。先添加筛选条件，再点「收藏当前筛选」；收藏只替换筛选，不影响排序与数据。";
}

export function favCountLabel(count: number): string {
  return count === 0 ? "收藏 0 条" : `收藏 ${count} 条`;
}

/** Rename a saved filter set, refusing empty or colliding names. */
export function renameFilterFav(map: FilterFavMap, from: string, to: string): FilterFavMap {
  const clean = to.trim();
  if (from === "" || clean === "" || clean === from) return map;
  const entry = map[from];
  if (!entry) return map;
  const next = { ...map };
  delete next[from];
  next[clean] = { ...entry, name: clean };
  return next;
}

export function renameFavNotice(from: string, to: string): string {
  return `已将筛选收藏「${from}」改名为「${to}」`;
}
