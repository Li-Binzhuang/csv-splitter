// Page setup and page breaks: how many printed pages the sheet needs at a given
// rows/columns-per-page, and which rendered rows/columns end a page. Pure maths —
// the grid only paints the class names this module chooses.

export interface PageSetup {
  rowsPerPage: number;
  colsPerPage: number;
  /** Paint the dashed page-break lines in the grid. */
  showLines: boolean;
}

export const PAGE_SETUP_KEY = "csvx.pagesetup.v1";
export const ROW_RANGE = { min: 5, max: 200 } as const;
export const COL_RANGE = { min: 1, max: 40 } as const;

export const DEFAULT_PAGE_SETUP: PageSetup = { rowsPerPage: 40, colsPerPage: 8, showLines: false };

export type PageSetupStore = Record<string, PageSetup>;

function clamp(value: number, min: number, max: number, fallback: number): number {
  if (!Number.isFinite(value)) return fallback;
  return Math.min(max, Math.max(min, Math.round(value)));
}

export function normalizeSetup(setup: Partial<PageSetup> | null | undefined): PageSetup {
  return {
    rowsPerPage: clamp(Number(setup?.rowsPerPage ?? DEFAULT_PAGE_SETUP.rowsPerPage), ROW_RANGE.min, ROW_RANGE.max, DEFAULT_PAGE_SETUP.rowsPerPage),
    colsPerPage: clamp(Number(setup?.colsPerPage ?? DEFAULT_PAGE_SETUP.colsPerPage), COL_RANGE.min, COL_RANGE.max, DEFAULT_PAGE_SETUP.colsPerPage),
    showLines: Boolean(setup?.showLines ?? DEFAULT_PAGE_SETUP.showLines),
  };
}

/** ceil(rows / rowsPerPage) × ceil(cols / colsPerPage), never below one page. */
export function pageCount(totalRows: number, totalCols: number, setup: PageSetup): number {
  const rows = Math.max(0, Math.floor(totalRows));
  const cols = Math.max(0, Math.floor(totalCols));
  const pagesDown = Math.max(1, Math.ceil(rows / setup.rowsPerPage));
  const pagesAcross = Math.max(1, Math.ceil(cols / setup.colsPerPage));
  return pagesDown * pagesAcross;
}

/** 0-based row indexes after which a page ends (the break sits below that row). */
export function rowBreaks(totalRows: number, rowsPerPage: number): number[] {
  const breaks: number[] = [];
  for (let row = rowsPerPage - 1; row < totalRows - 1; row += rowsPerPage) breaks.push(row);
  return breaks;
}

export function colBreaks(totalCols: number, colsPerPage: number): number[] {
  const breaks: number[] = [];
  for (let col = colsPerPage - 1; col < totalCols - 1; col += colsPerPage) breaks.push(col);
  return breaks;
}

/** True when the row ends a page (its 1-based number is a multiple of the page size). */
export function endsRowPage(row: number, rowsPerPage: number): boolean {
  return rowsPerPage > 0 && (row + 1) % rowsPerPage === 0;
}

export function endsColPage(col: number, colsPerPage: number): boolean {
  return colsPerPage > 0 && (col + 1) % colsPerPage === 0;
}

/** Which page a cell sits on: 1-based page number, row page and column page. */
export function pageOf(
  row: number,
  col: number,
  setup: PageSetup,
  totalCols: number,
): { pageRow: number; pageCol: number; page: number } {
  const pageRow = Math.floor(Math.max(0, row) / setup.rowsPerPage) + 1;
  const pageCol = Math.floor(Math.max(0, col) / setup.colsPerPage) + 1;
  const across = Math.max(1, Math.ceil(Math.max(1, totalCols) / setup.colsPerPage));
  return { pageRow, pageCol, page: (pageRow - 1) * across + pageCol };
}

/** "共 6,036 页 · 第 1 页 · 每页 10 行 × 2 列". */
export function pageSummary(totalRows: number, totalCols: number, setup: PageSetup, currentPage = 1): string {
  const pages = pageCount(totalRows, totalCols, setup);
  return `共 ${pages.toLocaleString()} 页 · 第 ${currentPage} 页 · 每页 ${setup.rowsPerPage} 行 × ${setup.colsPerPage} 列`;
}

/** The breaks visible in [from, to) — the grid paints exactly these. */
export function breaksInWindow(from: number, to: number, rowsPerPage: number): number[] {
  const breaks: number[] = [];
  const start = Math.max(0, Math.floor(from));
  const end = Math.max(start, Math.floor(to));
  for (let row = start; row < end; row += 1) {
    if (endsRowPage(row, rowsPerPage)) breaks.push(row);
  }
  return breaks;
}

export function setupFor(store: PageSetupStore, path: string): PageSetup {
  return normalizeSetup(store[path]);
}

export function withSetup(store: PageSetupStore, path: string, setup: PageSetup): PageSetupStore {
  const next = { ...store };
  const safe = normalizeSetup(setup);
  if (
    safe.rowsPerPage === DEFAULT_PAGE_SETUP.rowsPerPage &&
    safe.colsPerPage === DEFAULT_PAGE_SETUP.colsPerPage &&
    !safe.showLines
  ) {
    delete next[path];
  } else {
    next[path] = safe;
  }
  return next;
}

export function parseSetupStore(raw: string | null): PageSetupStore {
  if (!raw) return {};
  try {
    const value: unknown = JSON.parse(raw);
    if (!value || typeof value !== "object" || Array.isArray(value)) return {};
    const store: PageSetupStore = {};
    for (const [path, entry] of Object.entries(value as Record<string, unknown>)) {
      if (!entry || typeof entry !== "object") continue;
      store[path] = normalizeSetup(entry as Partial<PageSetup>);
    }
    return store;
  } catch {
    return {};
  }
}

export function loadPageSetupStore(): PageSetupStore {
  try {
    return parseSetupStore(globalThis.localStorage?.getItem(PAGE_SETUP_KEY) ?? null);
  } catch {
    return {};
  }
}

export function savePageSetupStore(store: PageSetupStore): void {
  try {
    globalThis.localStorage?.setItem(PAGE_SETUP_KEY, JSON.stringify(store));
  } catch {
    // Blocked storage must not break the grid.
  }
}
