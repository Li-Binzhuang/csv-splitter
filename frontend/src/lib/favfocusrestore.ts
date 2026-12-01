// After the favourites dialog closes, focus returns to the sheet grid so
// arrow-key navigation resumes without an extra click.

export function restoreFocusTarget(): "grid" {
  return "grid";
}

export function restoreFocusCount(): number {
  return 1;
}
