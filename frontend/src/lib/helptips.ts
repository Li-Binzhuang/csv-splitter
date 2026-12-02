// The help overlay teaches shortcuts. A handful of things people kept asking about are
// not keys — they are a button that appears in the corner — so they get their own list,
// and each row names the exact label that button carries.

export interface UsageTip {
  /** The words on screen, so the row can be matched by eye. */
  label: string;
  /** One sentence: where it is and what it does. */
  where: string;
  /** The file that defines this label; the guard test reads it. */
  source: string;
}

export const USAGE_TIPS: readonly UsageTip[] = [
  {
    label: "恢复这次筛选",
    where: "状态栏「最近：」旁边——点一下回到上一次的筛选与排序，换过表时会说明为什么不行。",
    source: "lib/replay.ts",
  },
  {
    label: "撤销删除",
    where: "删行之后的提示条上——撤销只会撤最近一次写入，删完再删别的就换目标了。",
    source: "lib/undoaction.ts",
  },
  {
    label: "搜索命令",
    where: "右上角——所有菜单命令都在里面，打几个字就能找到，不用记菜单在哪。",
    source: "App.tsx",
  },
  {
    label: "收起图表",
    where: "图表标题栏——只把画布收起来，图表本身不会删；拖动下边缘可以改高度。",
    source: "lib/chartpane.ts",
  },
  {
    label: "导入追加",
    where: "文件菜单里——把另一张表的数据接在当前表后面，列名对不上时会先告诉你差在哪。",
    source: "lib/menus.ts",
  },
  {
    label: "分隔符",
    where: "底部状态栏——整张表挤成一列时就是它认错了，换成分号或制表符即可。",
    source: "components/DataTable.tsx",
  },
  {
    label: "全部清除",
    where: "条件格式管理器底部——清空前会先问一句，只为显示颜色服务，数据不动。",
    source: "components/RuleManagerDialog.tsx",
  },
];

/** Filters the tips the same way the shortcut list is filtered: plain substring. */
export function filterTips(query: string, tips: readonly UsageTip[] = USAGE_TIPS): UsageTip[] {
  const needle = query.trim();
  if (needle === "") return [...tips];
  return tips.filter((tip) => tip.label.includes(needle) || tip.where.includes(needle));
}
