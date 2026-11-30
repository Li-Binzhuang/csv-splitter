// Recent views per sheet: the last few filter+sort combinations, so a user can
// step back to "the view I had a minute ago" without retyping anything.

import { describeClause } from "./filterchips.ts";

export const VIEW_HISTORY_KEY = "csvx.viewhistory.v1";
export const HISTORY_LIMIT = 5;

export interface ViewEntry {
  where: string;
  order: string;
}

export interface HistoryMap {
  [path: string]: ViewEntry[];
}

export function sameView(a: ViewEntry, b: ViewEntry): boolean {
  return a.where === b.where && a.order === b.order;
}

/** Newest first, no duplicates, capped. Re-selecting an old view moves it up. */
export function pushView(history: readonly ViewEntry[], view: ViewEntry, limit = HISTORY_LIMIT): ViewEntry[] {
  if (view.where.trim() === "" && view.order.trim() === "") return [...history];
  const rest = history.filter((entry) => !sameView(entry, view));
  return [view, ...rest].slice(0, Math.max(1, limit));
}

function describeOrder(order: string): string {
  if (order.trim() === "") return "";
  const parts = order
    .split(",")
    .map((part) => part.trim())
    .filter(Boolean)
    .map((part) => {
      const [column, direction] = part.split(":");
      return `${column} ${(direction ?? "asc").toLowerCase() === "desc" ? "降序" : "升序"}`;
    });
  return parts.join("，");
}

/** "city 等于 Puebla · amount 降序" or "全部行" for the empty view. */
export function viewLabel(view: ViewEntry): string {
  const parts: string[] = [];
  const where = view.where
    .split("|")
    .map((clause) => clause.trim())
    .filter(Boolean)
    .map(describeClause);
  if (where.length > 0) parts.push(where.join(" 且 "));
  const order = describeOrder(view.order);
  if (order !== "") parts.push(`排序 ${order}`);
  return parts.length === 0 ? "全部行" : parts.join(" · ");
}

export function loadHistory(): HistoryMap {
  try {
    const raw = globalThis.localStorage?.getItem(VIEW_HISTORY_KEY);
    if (!raw) return {};
    const parsed: unknown = JSON.parse(raw);
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return {};
    const map: HistoryMap = {};
    for (const [path, list] of Object.entries(parsed as Record<string, unknown>)) {
      if (!Array.isArray(list)) continue;
      const entries: ViewEntry[] = [];
      for (const item of list) {
        if (!item || typeof item !== "object") continue;
        const entry = item as Record<string, unknown>;
        if (typeof entry.where === "string" && typeof entry.order === "string") {
          entries.push({ where: entry.where, order: entry.order });
        }
      }
      map[path] = entries.slice(0, HISTORY_LIMIT);
    }
    return map;
  } catch {
    return {};
  }
}

export function saveHistory(map: HistoryMap): void {
  try {
    globalThis.localStorage?.setItem(VIEW_HISTORY_KEY, JSON.stringify(map));
  } catch {
    // Blocked storage must not break the grid.
  }
}
