// Theme preference: system / light / dark. Pure resolution here; the DOM
// application is a thin wrapper so tests never need a browser.

export type ThemePreference = "system" | "light" | "dark";
export type ResolvedTheme = "light" | "dark";

export const THEME_KEY = "csvx.theme.v1";

export function parseTheme(raw: string | null | undefined): ThemePreference {
  return raw === "light" || raw === "dark" || raw === "system" ? raw : "system";
}

/** Which palette to paint; `systemDark` comes from matchMedia. */
export function resolveTheme(
  preference: ThemePreference,
  systemDark: boolean,
): ResolvedTheme {
  if (preference === "light") return "light";
  if (preference === "dark") return "dark";
  return systemDark ? "dark" : "light";
}

export function loadTheme(): ThemePreference {
  try {
    return parseTheme(globalThis.localStorage?.getItem(THEME_KEY));
  } catch {
    return "system";
  }
}

export function saveTheme(preference: ThemePreference): void {
  try {
    globalThis.localStorage?.setItem(THEME_KEY, preference);
  } catch {
    // Storage can be blocked; the workbench still paints with the resolved theme.
  }
}

/** Paint the resolved theme on the document; a no-op outside a browser. */
export function applyTheme(resolved: ResolvedTheme): void {
  const root = globalThis.document?.documentElement;
  if (root) root.dataset.theme = resolved;
}
