// Open-workbook tabs: every file the user opened is one tab, and the active tab
// is the sheet on screen. Pure list logic lives here so the strip only renders;
// nothing in this module needs a browser.

export interface WorkTab {
  /** Path relative to the served root, as `/files` returned it. */
  path: string;
  /** Folder the file was listed from, so a tab can reopen its listing. */
  dir: string;
}

export const WORK_TABS_KEY = "csvx.worktabs.v1";
export const WORK_TABS_MAX = 8;

/** Basename for a tab label; the full path stays in the tooltip. */
export function tabLabel(path: string): string {
  const clean = path.replace(/\\/g, "/").replace(/\/+$/, "");
  const cut = clean.lastIndexOf("/");
  const name = cut >= 0 ? clean.slice(cut + 1) : clean;
  return name === "" ? path : name;
}

function parentLabel(path: string): string {
  const parts = path.replace(/\\/g, "/").split("/").filter(Boolean);
  return parts.slice(-2).join("/");
}

/**
 * Opening an already-open file only refreshes its folder; a new file appends at
 * the end (like a workbook tab) and the oldest one drops once the strip is full.
 */
export function openTab(tabs: WorkTab[], entry: WorkTab, max = WORK_TABS_MAX): WorkTab[] {
  if (tabs.some((tab) => tab.path === entry.path)) {
    return tabs.map((tab) =>
      tab.path === entry.path && tab.dir !== entry.dir ? { ...tab, dir: entry.dir } : tab,
    );
  }
  const limited = tabs.length >= max ? tabs.slice(tabs.length - max + 1) : tabs;
  return [...limited, { path: entry.path, dir: entry.dir }];
}

/**
 * Closing a tab hands the grid to the right neighbour, then the left one; an
 * empty strip means the landing view. Closing a background tab changes nothing.
 */
export function closeTab(
  tabs: WorkTab[],
  path: string,
  active: string,
): { tabs: WorkTab[]; active: string } {
  const index = tabs.findIndex((tab) => tab.path === path);
  if (index < 0) return { tabs, active };
  const next = tabs.filter((tab) => tab.path !== path);
  if (path !== active) return { tabs: next, active };
  const neighbour = next[index] ?? next[index - 1];
  return { tabs: next, active: neighbour ? neighbour.path : "" };
}

/** Clicking a tab activates it; an unknown path leaves the grid where it is. */
export function activateTab(tabs: WorkTab[], path: string, active: string): string {
  return tabs.some((tab) => tab.path === path) ? path : active;
}

/** ArrowLeft / ArrowRight on the strip: wraps around, and stays put on one tab. */
export function stepTab(tabs: WorkTab[], active: string, direction: -1 | 1): string {
  if (tabs.length === 0) return "";
  const index = tabs.findIndex((tab) => tab.path === active);
  if (index < 0) return tabs[0].path;
  const next = (index + direction + tabs.length) % tabs.length;
  return tabs[next].path;
}

export interface TabSlot {
  path: string;
  label: string;
  /** 1-based position in the strip. */
  position: number;
  count: number;
  active: boolean;
}

/**
 * The strip's rows: exactly one slot per open file, so the rendered tab count is
 * the number of open files by construction.
 */
export function tabSlots(tabs: WorkTab[], active: string): TabSlot[] {
  const labels = uniqueLabels(tabs);
  return tabs.map((tab, index) => ({
    path: tab.path,
    label: labels[index],
    position: index + 1,
    count: tabs.length,
    active: tab.path === active,
  }));
}

/** Two files named the same read `parent/name.csv` instead of twice `name.csv`. */
function uniqueLabels(tabs: WorkTab[]): string[] {
  const base = tabs.map((tab) => tabLabel(tab.path));
  const seen = new Map<string, number>();
  for (const label of base) seen.set(label, (seen.get(label) ?? 0) + 1);
  return base.map((label, index) =>
    (seen.get(label) ?? 0) > 1 ? parentLabel(tabs[index].path) : label,
  );
}

/** Acceptance readout: the tab strip length is the number of open files. */
export function tabCount(tabs: WorkTab[]): number {
  return tabs.length;
}

/** "2 / 3" for the strip footer, or "0 / 0" when nothing is open. */
export function tabPositionLabel(tabs: WorkTab[], active: string): string {
  const index = tabs.findIndex((tab) => tab.path === active);
  return `${index < 0 ? 0 : index + 1} / ${tabs.length}`;
}

/** Screen-reader label for one tab: name plus position in the strip. */
export function tabAriaLabel(slot: TabSlot): string {
  return `${slot.label}，第 ${slot.position} 个，共 ${slot.count} 个`;
}

/** Tabs whose file vanished from the listed folder are dropped, others kept. */
export function pruneTabs(tabs: WorkTab[], files: string[], dir: string): WorkTab[] {
  const listed = new Set(files);
  return tabs.filter((tab) => tab.dir !== dir || listed.has(tab.path));
}

/** Parse a stored strip defensively: unknown shapes become an empty list. */
export function parseTabs(raw: string | null, max = WORK_TABS_MAX): WorkTab[] {
  if (!raw) return [];
  try {
    const value: unknown = JSON.parse(raw);
    if (!Array.isArray(value)) return [];
    const tabs: WorkTab[] = [];
    for (const item of value) {
      if (!item || typeof item !== "object") continue;
      const path = (item as { path?: unknown }).path;
      const dir = (item as { dir?: unknown }).dir;
      if (typeof path === "string" && path !== "" && typeof dir === "string") {
        if (!tabs.some((tab) => tab.path === path)) tabs.push({ path, dir });
      }
    }
    const capped = tabs.slice(0, max);
    return capped;
  } catch {
    return [];
  }
}

export function loadTabs(): WorkTab[] {
  try {
    return parseTabs(globalThis.localStorage?.getItem(WORK_TABS_KEY) ?? null);
  } catch {
    return [];
  }
}

export function saveTabs(tabs: WorkTab[]): void {
  try {
    globalThis.localStorage?.setItem(WORK_TABS_KEY, JSON.stringify(tabs));
  } catch {
    // A blocked/full storage must not break the workbench.
  }
}
