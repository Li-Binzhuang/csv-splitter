// Which secondary panels are collapsed. Stored per panel id so a reload keeps
// the workspace the way the user left it; the table is never collapsible.

export const PANELS_KEY = "csvx.panels.v1";
export const COLLAPSIBLE_PANELS = [
  "stats",
  "validate",
  "book",
  "insights",
  "report",
  "catalog",
] as const;
export type PanelId = (typeof COLLAPSIBLE_PANELS)[number];

export interface PanelState {
  [id: string]: boolean;
}

export function isCollapsed(state: PanelState, id: string): boolean {
  return state[id] === true;
}

export function togglePanel(state: PanelState, id: string): PanelState {
  return { ...state, [id]: !isCollapsed(state, id) };
}

export function loadPanels(): PanelState {
  try {
    const raw = globalThis.localStorage?.getItem(PANELS_KEY);
    if (!raw) return {};
    const value: unknown = JSON.parse(raw);
    if (!value || typeof value !== "object" || Array.isArray(value)) return {};
    const state: PanelState = {};
    for (const [id, flag] of Object.entries(value as Record<string, unknown>)) {
      if (flag === true) state[id] = true;
    }
    return state;
  } catch {
    return {};
  }
}

export function savePanels(state: PanelState): void {
  try {
    globalThis.localStorage?.setItem(PANELS_KEY, JSON.stringify(state));
  } catch {
    // Blocked storage must not break the workspace.
  }
}
