// Delimiter is not a detail a user can be expected to know, but when the guess is wrong
// the whole file shows up as a single column — and there was no way out of that.
//
// The backend already understands `delim=tab|semicolon|pipe`; this is the menu for it.

export type DelimiterId = "auto" | "," | "tab" | ";" | "|";

export interface DelimiterOption {
  id: DelimiterId;
  label: string;
}

export const DELIMITER_OPTIONS: readonly DelimiterOption[] = [
  { id: "auto", label: "自动识别" },
  { id: ",", label: "逗号 ," },
  { id: "tab", label: "制表符 Tab" },
  { id: ";", label: "分号 ;" },
  { id: "|", label: "竖线 |" },
];

/** The `delim` query value; `auto` sends nothing and lets the reader decide. */
export function delimParam(id: DelimiterId): string | undefined {
  return id === "auto" ? undefined : id;
}

/** What the reader actually used, in the same words the menu uses. */
export function delimiterLabel(value: string | undefined): string {
  const raw = value ?? "";
  // A real tab is whitespace: trim() would erase it.
  if (raw === "\t" || raw.trim() === "tab") return "制表符";
  const key = raw.trim();
  if (key === ";") return "分号";
  if (key === "|") return "竖线";
  if (key === ",") return "逗号";
  return key ? key : "";
}

const KEY = "csvx.delim.v1";

function readStore(): Record<string, DelimiterId> {
  try {
    const raw = globalThis.localStorage?.getItem(KEY);
    const parsed = raw ? JSON.parse(raw) : {};
    return parsed && typeof parsed === "object" ? parsed : {};
  } catch {
    return {};
  }
}

export function loadDelimiter(path: string): DelimiterId {
  const stored = readStore()[path];
  return DELIMITER_OPTIONS.some((option) => option.id === stored) ? stored : "auto";
}

export function saveDelimiter(path: string, id: DelimiterId): void {
  try {
    const store = readStore();
    if (id === "auto") delete store[path];
    else store[path] = id;
    globalThis.localStorage?.setItem(KEY, JSON.stringify(store));
  } catch {
    // The choice still applies to this session; it just will not be remembered.
  }
}
