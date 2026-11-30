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
