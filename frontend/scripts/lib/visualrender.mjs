// Is this the same renderer the baseline was measured on?
//
// Pixels are only comparable inside one renderer. Chrome version and platform cover the
// obvious cases; the *flags* cover the one that is invisible over CDP — I rebased a
// baseline from a hand-started headless Chrome that differed only in `--no-sandbox
// --disable-gpu`, and every later gate run reported "suspect" for identical CSS. Same
// version, same platform, different rasterisation.
//
// Pure: the E2E passes the two stamps, tests pass literals.

/** What identifies a renderer for baseline purposes. */
export function rendererStamp({ chrome = "", platform = "", flags = "" } = {}) {
  return { chrome: String(chrome), platform: String(platform), flags: String(flags) };
}

/**
 * Name the parts that do not match, or `[]` when the renderer is the same.
 *
 * A baseline that recorded no flags cannot be compared on flags: unknown is not a
 * mismatch, or every pre-existing baseline would be treated as foreign.
 */
export function rendererDrift(previous, current) {
  if (!previous) return [];
  const drifted = [];
  if (previous.chrome && current.chrome && previous.chrome !== current.chrome) drifted.push("chrome");
  if (previous.platform && current.platform && previous.platform !== current.platform) drifted.push("platform");
  if (previous.flags && current.flags && previous.flags !== current.flags) drifted.push("flags");
  return drifted;
}

/** One sentence a person can act on. */
export function rendererDriftText(previous, current, drifted) {
  if (drifted.length === 0) return "";
  const parts = drifted.map((field) => `${field}: ${JSON.stringify(previous[field])} → ${JSON.stringify(current[field])}`);
  return `baseline comes from another renderer (${parts.join(", ")}); nothing was compared`;
}
