// A download leaves no trace in the app: the file goes wherever the browser puts it. The
// app can at least say which file it just handed over, so "我刚才导出的那个东西呢" has an
// answer without opening the downloads panel.

export interface DownloadFacts {
  /** The file name the browser was given. */
  name: string;
  /** For a split export: which part, 1-based. */
  part?: number;
  /** Total parts, when the export was split. */
  parts?: number;
}

export function downloadNote(facts: DownloadFacts): string {
  const name = facts.name.trim();
  if (!name) return "";
  const which =
    facts.part && facts.parts ? `第 ${facts.part}/${facts.parts} 卷 · ` : "";
  // Naming the folder would be a lie on macOS Safari and on any custom download setting;
  // say what is true everywhere instead.
  return `${which}已交给浏览器下载：${name}——它默认进「下载」文件夹，浏览器若问过位置就以你选的为准。`;
}

/**
 * The part number the dialog already shows. `exportParts()` numbers volumes from 1, so the
 * note must not add another one: 第 2 卷 labelled as 第 3 卷 is worse than no sentence.
 */
export function partFacts(index: number, total: number, name: string): DownloadFacts {
  return { name, part: index, parts: total };
}

/** True when the app can honestly say a file left: only when a name is known. */
export function canAnnounce(name: string): boolean {
  return name.trim() !== "";
}
