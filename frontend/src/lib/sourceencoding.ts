// What the file is encoded as, said where the user can see it.
//
// The grid shows decoded text, so a GBK sheet looks exactly like a UTF-8 one. That is good
// until something goes wrong downstream (an export that opens as mojibake in another
// machine, a share with someone whose tool assumes UTF-8). One chip in the status line is
// enough, and only when it is not the default.

export interface EncodingBadge {
  show: boolean;
  text: string;
  hint: string;
}

const LABELS: Record<string, string> = {
  "utf-8": "UTF-8",
  gbk: "GBK",
  "utf-16le": "UTF-16 LE",
  "utf-16be": "UTF-16 BE",
  "windows-1252": "Windows-1252",
  latin1: "Latin-1",
};

/** `gbk` → `GBK`; unknown names pass through upper-cased rather than disappearing. */
export function encodingLabel(encoding: string | undefined): string {
  const key = (encoding ?? "").trim().toLowerCase();
  if (!key) return "";
  return LABELS[key] ?? key.toUpperCase();
}

/**
 * Show a chip only when the source is not UTF-8: the common case needs no explanation,
 * and a permanent badge becomes wallpaper.
 */
export function encodingBadge(encoding: string | undefined): EncodingBadge {
  const key = (encoding ?? "").trim().toLowerCase();
  if (!key || key === "utf-8") return { show: false, text: "", hint: "" };
  const label = encodingLabel(key);
  return {
    show: true,
    text: label,
    hint: `这个文件按 ${label} 解码后显示与导出；导出时还可以另选编码`,
  };
}

/**
 * Turn a path from `/book` into the relative one the API accepts.
 *
 * `/book` reports absolute paths inside its root, and the server refuses anything that is
 * not relative to that root — so clicking one of its sheets used to open an empty grid
 * ("no such file inside the served directory"). Strip the root, keep the rest.
 */
export function sheetPathInRoot(path: string, root: string): string {
  if (!path || !root) return path;
  const normalise = (value: string) => value.replace(/\\/g, "/").replace(/\/+$/, "");
  const target = normalise(path);
  const base = normalise(root);
  if (target === base) return "";
  if (!target.startsWith(`${base}/`)) return path;
  return target.slice(base.length + 1);
}

/**
 * Does this row look like text that was decoded with the wrong codec?
 *
 * A file whose header is GBK and whose body is UTF-8 cannot be decoded by either side: decoded as
 * GBK the header is fine and the body reads `鍖椾含`; decoded as UTF-8 the header is rubbish and the
 * body is fine. Either way the tell is the same — a run of characters from the CJK compatibility
 * ideographs and the private-use area, which real Chinese text rarely produces, plus U+FFFD.
 *
 * Only definite signals count (U+FFFD, compatibility ideographs, private use): a warning that
 * also fires on ordinary Chinese would be ignored exactly when it matters.
 */
export function looksMisdecoded(text: string): boolean {
  if (!text) return false;
  let suspicious = 0;
  for (const character of text) {
    const code = character.codePointAt(0) ?? 0;
    const replacement = code === 0xfffd;
    const compatibility = code >= 0xf900 && code <= 0xfaff;
    // `鍖椾含` (GBK read as UTF-8) sits in the ordinary CJK block, so a range test cannot see it
    // without a frequency table. This deliberately does not try: it fires only on characters a
    // correct decode never produces — U+FFFD, the compatibility ideographs and the private-use area.
    // A warning that cries wolf on ordinary Chinese would be ignored exactly when it matters.
    const privateUse = code >= 0xe000 && code <= 0xf8ff;
    const rareRadical = code >= 0x2e80 && code <= 0x2eff;
    if (replacement || compatibility || privateUse || rareRadical) suspicious += 1;
  }
  // One is enough here: this is only asked about a sheet's column names, where a replacement
  // character has no legitimate reading.
  return suspicious >= 1;
}

/** The sentence shown when a cell looks mis-decoded, or "" when it does not. */
export function misdecodedHint(text: string, encoding: string | undefined): string {
  if (!looksMisdecoded(text)) return "";
  const label = encodingLabel(encoding) || "当前的编码";
  return `表头里有按 ${label} 解不出来的字符——文件里可能混了两种编码；换一个编码重新打开试试`;
}
