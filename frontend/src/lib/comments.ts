// Cell notes: kept only in the browser, keyed by sheet + A1 address. They never
// touch the journal or the backend; clearing the text removes the note.

import { cellAddress } from "./grid.ts";

export const COMMENTS_KEY = "csvx.comments.v1";

export interface CommentStore {
  [path: string]: { [address: string]: string };
}

export function commentAddress(row: number, col: number): string {
  return cellAddress(row, col);
}

export function getComment(store: CommentStore, path: string, row: number, col: number): string {
  return store[path]?.[commentAddress(row, col)] ?? "";
}

/** An empty note is a removal, so the store never carries blank entries. */
export function setComment(
  store: CommentStore,
  path: string,
  row: number,
  col: number,
  text: string,
): CommentStore {
  const forPath = { ...(store[path] ?? {}) };
  const trimmed = text.trim();
  if (trimmed === "") delete forPath[commentAddress(row, col)];
  else forPath[commentAddress(row, col)] = trimmed;
  return { ...store, [path]: forPath };
}

export function commentCount(store: CommentStore, path: string): number {
  return Object.keys(store[path] ?? {}).length;
}

export function loadComments(): CommentStore {
  try {
    const raw = globalThis.localStorage?.getItem(COMMENTS_KEY);
    if (!raw) return {};
    const parsed: unknown = JSON.parse(raw);
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return {};
    const store: CommentStore = {};
    for (const [path, notes] of Object.entries(parsed as Record<string, unknown>)) {
      if (!notes || typeof notes !== "object" || Array.isArray(notes)) continue;
      const forPath: { [address: string]: string } = {};
      for (const [address, text] of Object.entries(notes as Record<string, unknown>)) {
        if (typeof text === "string" && text.trim() !== "") forPath[address] = text;
      }
      store[path] = forPath;
    }
    return store;
  } catch {
    return {};
  }
}

export function saveComments(store: CommentStore): void {
  try {
    globalThis.localStorage?.setItem(COMMENTS_KEY, JSON.stringify(store));
  } catch {
    // Blocked storage must not break the grid.
  }
}
