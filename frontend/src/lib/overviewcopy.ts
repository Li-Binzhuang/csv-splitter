// Clipboard text for the overview's visible column order: names only, comma
// separated, so it can be pasted into notes or a sheet header row.

export function columnNamesText(columns: readonly { name: string }[]): string {
  return columns.map((column) => column.name).join(", ");
}

export function columnNamesCopyLabel(count: number): string {
  return `复制列名清单（${count}）`;
}
