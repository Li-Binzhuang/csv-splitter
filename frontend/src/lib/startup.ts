// Which sheet a workbench opens on start. The product rule is: never land on an
// empty picker — a table must be on screen immediately.

import type { RecentEntry } from "./recent";

/** Last file in this folder, else big.csv, else any csv/tsv, else anything. */
export function pickStartFile(
  files: string[],
  recent: RecentEntry[],
  dir: string,
): string | null {
  if (files.length === 0) return null;
  const remembered = recent.find((entry) => entry.dir === dir);
  if (remembered && files.includes(remembered.path)) return remembered.path;
  const big = files.find((entry) => entry.toLowerCase().endsWith("big.csv"));
  if (big) return big;
  const tabular = files.find((entry) => /\.(csv|tsv)$/i.test(entry));
  return tabular ?? files[0];
}
