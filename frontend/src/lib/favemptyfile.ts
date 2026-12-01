// Empty import file feedback: a JSON file can be valid yet contain zero usable
// filter sets (each needs a name and at least one clause).

export function emptyFileHint(): string {
  return "文件中没有可用收藏（每条需要名称与至少 1 个筛选条件）。";
}

export function isEmptyImport(count: number): boolean {
  return count === 0;
}
