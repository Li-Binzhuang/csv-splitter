// Import file-type guard: only .json files are accepted for saved filter sets.

export function isJsonFile(fileName: string): boolean {
  return /\.json$/i.test(fileName.trim());
}

export function fileTypeHint(fileName: string): string {
  if (fileName.trim() === "") return "";
  return isJsonFile(fileName)
    ? "将读取该 JSON 收藏文件"
    : `「${fileName}」不是 JSON 文件，请选择 .json 收藏文件`;
}

export function fileTypeError(fileName: string): boolean {
  return fileName.trim() !== "" && !isJsonFile(fileName);
}
