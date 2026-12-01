// Explain a clipboard write failure instead of silently doing nothing.

export function clipboardErrorHint(): string {
  return "无法写入剪贴板，请手动选择条件复制。";
}

export function clipboardErrorCount(): number {
  return 1;
}
