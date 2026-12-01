// Row density: the virtual table recomputes its window from the row height, so a
// compact mode is a pure number change — no extra fetshing or backend work.

export const DENSITY_KEY = "csvx.density.v1";
export const DENSITIES = { comfortable: 24, compact: 18 } as const;
export type Density = keyof typeof DENSITIES;

export function normalizeDensity(value: unknown): Density {
  return value === "compact" ? "compact" : "comfortable";
}

export function rowHeightFor(density: Density): number {
  return DENSITIES[normalizeDensity(density)];
}

export function loadDensity(): Density {
  try {
    return normalizeDensity(globalThis.localStorage?.getItem(DENSITY_KEY));
  } catch {
    return "comfortable";
  }
}

export function saveDensity(density: Density): void {
  try {
    globalThis.localStorage?.setItem(DENSITY_KEY, normalizeDensity(density));
  } catch {
    // Blocked storage must not break the table.
  }
}

/** The same row occupies fewer pixels in compact mode; this is the scroll math. */
export function scrollOffsetFor(row: number, density: Density): number {
  return Math.max(0, row) * rowHeightFor(density);
}

/**
 * The height used for scroll maths. The configured number is what CSS asks for; the
 * rendered row can be a fraction shorter (borders), and over hundreds of rows that
 * difference decides whether the cursor lands on the row the user sees. Measured wins.
 */
export function effectiveRowHeight(configured: number, measured: number): number {
  if (!Number.isFinite(configured) || configured <= 0) return measured > 0 ? measured : 1;
  if (!Number.isFinite(measured) || measured <= 0) return configured;
  return measured;
}

/** The scroll offset that puts `row` at the top of the viewport. */
export function rowOffset(row: number, step: number): number {
  const safeRow = Number.isFinite(row) && row > 0 ? row : 0;
  const safeStep = Number.isFinite(step) && step > 0 ? step : 1;
  return Math.round(safeRow * safeStep);
}
