// Six rows in a row with no headings is a list, not settings. Each group says what it is
// for and, where it matters, when a change takes effect — the address reconnects when you
// leave the field, the theme applies immediately.

export interface SettingsGroup {
  id: "connection" | "files" | "appearance";
  label: string;
  /** One sentence: what these rows control, and when a change takes effect. */
  note: string;
  /** Row labels that belong here, in the order they render. */
  rows: readonly string[];
}

export const SETTINGS_GROUPS: readonly SettingsGroup[] = [
  {
    id: "connection",
    label: "连接",
    note: "服务地址改完离开输入框就重连；连不上时右上角的圆点会变灰。",
    rows: ["服务状态", "服务地址"],
  },
  {
    id: "files",
    label: "文件",
    note: "选目录和要打开的表；对比文件会并排显示在下方。",
    rows: ["服务目录", "打开表格", "对比文件"],
  },
  {
    id: "appearance",
    label: "外观",
    note: "主题立即生效，只影响这台浏览器。",
    rows: ["主题"],
  },
];

/** Every row that must exist, in order — a guard against a row silently losing its group. */
export function settingsRowOrder(): string[] {
  return SETTINGS_GROUPS.flatMap((group) => group.rows);
}
