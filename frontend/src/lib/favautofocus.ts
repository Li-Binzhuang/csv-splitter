// On open, the favourites dialog focuses the save-name input so typing a new
// set name needs no extra click.

export function initialFocusField(): "name" {
  return "name";
}

export function autofocusCount(): number {
  return 1;
}
