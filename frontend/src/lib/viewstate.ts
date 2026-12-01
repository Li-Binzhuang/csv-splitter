// Per-sheet view memory: reopening a file restores the filter and sort that were
// active when it was last closed. A shared-link hash wins over this memory.

export const VIEW_KEY = "csvx.view.v1";

export interface SavedView {
  where: string;
  order: string;
}

export interface ViewStore {
  [path: string]: SavedView;
}

function isSavedView(value: unknown): value is SavedView {
  if (!value || typeof value !== "object" || Array.isArray(value)) return false;
  const entry = value as Record<string, unknown>;
  return typeof entry.where === "string" && typeof entry.order === "string";
}

export function loadStore(): ViewStore {
  try {
    const raw = globalThis.localStorage?.getItem(VIEW_KEY);
    if (!raw) return {};
    const parsed: unknown = JSON.parse(raw);
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return {};
    const store: ViewStore = {};
    for (const [path, value] of Object.entries(parsed as Record<string, unknown>)) {
      if (isSavedView(value)) store[path] = { where: value.where, order: value.order };
    }
    return store;
  } catch {
    return {};
  }
}

export function viewFor(store: ViewStore, path: string): SavedView | null {
  return store[path] ?? null;
}

export function setView(store: ViewStore, path: string, view: SavedView): ViewStore {
  return { ...store, [path]: { where: view.where, order: view.order } };
}

/** Clearing a view is just removing the path; an empty one is never stored. */
export function clearView(store: ViewStore, path: string): ViewStore {
  const next = { ...store };
  delete next[path];
  return next;
}

export function isEmptyView(view: SavedView): boolean {
  return view.where.trim() === "" && view.order.trim() === "";
}

/**
 * The store after `path` is given `view`: an empty view is *removed*, not saved as empty.
 *
 * The difference is not cosmetic. Saving `{where:"", order:""}` looks equivalent, but a
 * stale entry left behind re-applies the old filter on the next load — the reason a
 * cleared filter used to come back after a refresh.
 */
export function nextViewStore(store: ViewStore, path: string, view: SavedView): ViewStore {
  return isEmptyView(view) ? clearView(store, path) : setView(store, path, view);
}
