// The backend's report HTML starts with `source: <code>/Users/…/data/orders.csv</code>`.
// That absolute path names the machine it ran on, not anything the reader needs: a user
// opened `orders.csv` in this app and already knows which file it is. Strip the served
// root before showing the report, and let the backend keep writing what it writes.

/** The directory the report was run from, derived from the source line it prints. */
export function reportRoot(html: string, relativePath: string): string | null {
  const wanted = relativePath.replace(/^\/+/, "");
  if (!wanted) return null;
  for (const match of html.matchAll(/<code>([^<]*)<\/code>/g)) {
    const shown = match[1];
    const cut = shown.lastIndexOf(wanted);
    // Only a path that really ends with this file tells us where the root is.
    if (cut > 0) return shown.slice(0, cut);
  }
  return null;
}

/**
 * Replace the served root wherever it appears, so a report says `orders.csv` (or
 * `data/orders.csv`) instead of the absolute path of the machine that produced it.
 */
export function stripReportRoot(html: string, root: string | null): string {
  if (!root) return html;
  return html.split(root).join("");
}
