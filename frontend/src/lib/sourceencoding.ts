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
