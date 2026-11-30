// Named workspace snapshots: per-sheet view state only (no data). Charts travel
// as the raw spec JSON so restoring one needs no parsing here.

export const WORKSPACE_STORE_V1 = "csvx.workspaces.v1";

export interface WorkspaceSnapshot {
  name: string;
  path: string;
  widths: Record<string, number>;
  frozen: string[];
  clauses: string[];
  mode: string;
  order: string[];
  hidden: string[];
  charts: string;
}

export type WorkspaceMap = Record<string, WorkspaceSnapshot>;

export function parseWorkspaces(raw: string | null): WorkspaceMap {
  if (!raw) return {};
  try {
    const value: unknown = JSON.parse(raw);
    if (typeof value !== "object" || value === null) return {};
    const out: WorkspaceMap = {};
    for (const [key, entry] of Object.entries(value)) {
      if (typeof entry !== "object" || entry === null) continue;
      const item = entry as Record<string, unknown>;
      if (item.path !== undefined && typeof item.path !== "string") continue;
      out[key] = {
        name: typeof item.name === "string" ? item.name : key,
        path: typeof item.path === "string" ? item.path : "",
        widths: typeof item.widths === "object" && item.widths !== null ? (item.widths as Record<string, number>) : {},
        frozen: Array.isArray(item.frozen) ? item.frozen.filter((v) => typeof v === "string") : [],
        clauses: Array.isArray(item.clauses) ? item.clauses.filter((v) => typeof v === "string") : [],
        mode: typeof item.mode === "string" ? item.mode : "all",
        order: Array.isArray(item.order) ? item.order.filter((v) => typeof v === "string") : [],
        hidden: Array.isArray(item.hidden) ? item.hidden.filter((v) => typeof v === "string") : [],
        charts: typeof item.charts === "string" ? item.charts : "",
      };
    }
    return out;
  } catch {
    return {};
  }
}

export function saveWorkspace(map: WorkspaceMap, snapshot: WorkspaceSnapshot): WorkspaceMap {
  return { ...map, [snapshot.name]: snapshot };
}

export function removeWorkspace(map: WorkspaceMap, name: string): WorkspaceMap {
  const next = { ...map };
  delete next[name];
  return next;
}

export function snapshotsFor(map: WorkspaceMap, path: string): WorkspaceSnapshot[] {
  return Object.values(map)
    .filter((snapshot) => snapshot.path === path)
    .sort((a, b) => a.name.localeCompare(b.name));
}

export function snapshotSummary(snapshot: WorkspaceSnapshot): string {
  return `${snapshot.widths ? Object.keys(snapshot.widths).length : 0} 列宽 · 冻结 ${snapshot.frozen.length} · 筛选 ${snapshot.clauses.length} · 图表 ${snapshot.charts ? "✓" : "—"}`;
}
