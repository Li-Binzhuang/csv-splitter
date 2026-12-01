// Cancel an import preview: clear the parsed list, source filename and type error
// together so a second attempt starts from a clean slate.

export interface ImportDraft {
  pending: unknown[];
  fileName: string;
  error: boolean;
}

export function clearImportDraft(): ImportDraft {
  return { pending: [], fileName: "", error: false };
}

export function importDraftFields(): string[] {
  return ["pending", "fileName", "error"];
}
