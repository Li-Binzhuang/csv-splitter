// Show which file the import preview came from.

export function importSourceLabel(fileName: string): string {
  return fileName === "" ? "" : `来源文件：${fileName}`;
}

export function hasImportSource(fileName: string): boolean {
  return fileName !== "";
}
