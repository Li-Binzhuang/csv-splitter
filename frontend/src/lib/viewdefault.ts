// Suggested name when saving a view without a selected one. Keep it unique per
// sheet so the dialog opens with a usable default.

export function suggestViewName(existing: readonly string[]): string {
  for (let index = 1; index <= existing.length + 1; index += 1) {
    const name = `视图 ${index}`;
    if (!existing.includes(name)) return name;
  }
  return `视图 ${existing.length + 1}`;
}

export function hasSuggestedName(value: string): boolean {
  return value.trim() !== "";
}
