// Export/import saved filter sets as JSON. Imported entries are rebound to the
// current sheet and merged without dropping existing names.

import type { FilterFavMap, FilterFavourite } from "./filterfav.ts";

export function serializeFavs(favs: readonly FilterFavourite[]): string {
  return JSON.stringify({ version: 1, favourites: favs }, null, 2);
}

export function parseFavsJson(raw: string, path: string): FilterFavourite[] {
  try {
    const value: unknown = JSON.parse(raw);
    const list = Array.isArray(value)
      ? value
      : typeof value === "object" && value !== null && Array.isArray((value as Record<string, unknown>).favourites)
        ? ((value as Record<string, unknown>).favourites as unknown[])
        : [];
    const out: FilterFavourite[] = [];
    for (const item of list) {
      if (!item || typeof item !== "object") continue;
      const entry = item as Record<string, unknown>;
      const name = typeof entry.name === "string" ? entry.name.trim() : "";
      if (name === "") continue;
      const clauses = Array.isArray(entry.clauses)
        ? entry.clauses.filter((clause): clause is string => typeof clause === "string" && clause.trim() !== "")
        : [];
      if (clauses.length === 0) continue;
      out.push({ name, path, clauses, mode: entry.mode === "any" ? "any" : "all" });
    }
    return out;
  } catch {
    return [];
  }
}

export function mergeFavs(
  map: FilterFavMap,
  incoming: readonly FilterFavourite[],
): { map: FilterFavMap; added: number; skipped: number } {
  const next: FilterFavMap = { ...map };
  let added = 0;
  let skipped = 0;
  for (const fav of incoming) {
    if (next[fav.name]) {
      skipped += 1;
      continue;
    }
    next[fav.name] = fav;
    added += 1;
  }
  return { map: next, added, skipped };
}

export function importNotice(added: number, skipped: number): string {
  return `已导入 ${added} 条筛选收藏${skipped > 0 ? `，跳过 ${skipped} 条重名` : ""}`;
}
