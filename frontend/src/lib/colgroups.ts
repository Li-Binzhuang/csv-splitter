// Named column groups: collapsing one hides its columns, expanding restores
// exactly those columns. The grid's hidden set is the only stored view state.

export const COL_GROUPS_V1 = "csvx.colgroups.v1";

export interface ColumnGroup {
  name: string;
  path: string;
  columns: string[];
  collapsed: boolean;
}

export type ColumnGroupMap = Record<string, ColumnGroup>;

export function parseGroups(raw: string | null): ColumnGroupMap {
  if (!raw) return {};
  try {
    const value: unknown = JSON.parse(raw);
    if (typeof value !== "object" || value === null) return {};
    const out: ColumnGroupMap = {};
    for (const [key, entry] of Object.entries(value)) {
      if (typeof entry !== "object" || entry === null) continue;
      const item = entry as Record<string, unknown>;
      out[key] = {
        name: typeof item.name === "string" ? item.name : key,
        path: typeof item.path === "string" ? item.path : "",
        columns: Array.isArray(item.columns) ? item.columns.filter((v) => typeof v === "string") : [],
        collapsed: item.collapsed === true,
      };
    }
    return out;
  } catch {
    return {};
  }
}

export function saveGroup(map: ColumnGroupMap, group: ColumnGroup): ColumnGroupMap {
  return { ...map, [group.name]: group };
}

export function removeGroup(map: ColumnGroupMap, name: string): ColumnGroupMap {
  const next = { ...map };
  delete next[name];
  return next;
}

export function groupsFor(map: ColumnGroupMap, path: string): ColumnGroup[] {
  return Object.values(map)
    .filter((group) => group.path === path)
    .sort((a, b) => a.name.localeCompare(b.name));
}

/** The hidden set after collapsing/expanding one group. */
export function groupHidden(
  hidden: readonly string[],
  group: ColumnGroup,
  collapse: boolean,
): string[] {
  if (collapse) return [...new Set([...hidden, ...group.columns])];
  const remove = new Set(group.columns);
  return hidden.filter((column) => !remove.has(column));
}

export function groupSummary(group: ColumnGroup): string {
  return `${group.columns.length} 列 · ${group.collapsed ? "已折叠" : "展开"}`;
}
