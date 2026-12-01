// Copy a saved set's clauses as plain text (one clause per line).

import type { FilterFavourite } from "./filterfav.ts";

export function favClipboardText(fav: FilterFavourite): string {
  return fav.clauses.join("\n");
}

export function favClipboardNotice(fav: FilterFavourite): string {
  return `已复制 ${fav.clauses.length} 条条件：${fav.name}`;
}
