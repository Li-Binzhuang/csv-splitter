// Column descriptions: one free-text note per column, per sheet. They are
// documentation only and never touch the values or the journal.

export const COL_NOTES_V1 = "csvx.colnotes.v1";

export interface ColumnNote {
  column: string;
  text: string;
}

export type ColumnNoteStore = Record<string, Record<string, string>>;

export function parseColumnNotes(raw: string | null): ColumnNoteStore {
  if (!raw) return {};
  try {
    const value: unknown = JSON.parse(raw);
    if (typeof value !== "object" || value === null) return {};
    const out: ColumnNoteStore = {};
    for (const [path, notes] of Object.entries(value)) {
      if (typeof notes !== "object" || notes === null) continue;
      const forPath: Record<string, string> = {};
      for (const [column, text] of Object.entries(notes as Record<string, unknown>)) {
        if (typeof text === "string" && text.trim() !== "") forPath[column] = text;
      }
      out[path] = forPath;
    }
    return out;
  } catch {
    return {};
  }
}

export function setColumnNote(
  store: ColumnNoteStore,
  path: string,
  column: string,
  text: string,
): ColumnNoteStore {
  const forPath = { ...(store[path] ?? {}) };
  if (text.trim() === "") delete forPath[column];
  else forPath[column] = text.trim();
  return { ...store, [path]: forPath };
}

export function columnNotesFor(store: ColumnNoteStore, path: string): Record<string, string> {
  return store[path] ?? {};
}

export function notesCount(notes: Readonly<Record<string, string>>): number {
  return Object.keys(notes).length;
}

export function noteSummary(notes: Readonly<Record<string, string>>): string {
  return `${Object.keys(notes).length} 列有说明`;
}
