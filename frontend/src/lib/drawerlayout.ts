// On a wide screen the drawer sits beside the table and both get room. Below this width
// they cannot: a 280px drawer plus a table of eight columns leaves the table unusable, so
// the drawer floats over the table instead of pushing it.

/** Below this viewport width the drawer overlays the table instead of sharing the row. */
export const DRAWER_OVERLAY_BREAKPOINT = 1000;

export function drawerOverlays(viewportWidth: number): boolean {
  return Number.isFinite(viewportWidth) && viewportWidth > 0 && viewportWidth < DRAWER_OVERLAY_BREAKPOINT;
}

/** How wide an overlaid drawer may be: never the whole window, so the table shows through. */
export function overlayDrawerWidth(viewportWidth: number): number {
  const cap = Math.max(240, Math.round(viewportWidth * 0.92));
  return Math.min(420, cap);
}
